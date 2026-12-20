fn export_capture_rows(
    rows: &[ParsedRow],
    locale: &str,
    json: &Path,
    csv: &Path,
) -> Result<usize, nte_core::GuiError> {
    let capture = build_capture_import(rows, locale, 0)?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    export_capture(json, csv, capture.records, locale, &today)
}

fn print_paths(json: &Path, csv: Option<&Path>, raw: Option<&Path>) {
    println!("json={}", json.display());
    if let Some(csv) = csv {
        println!("csv={}", csv.display());
    }
    if let Some(raw) = raw {
        println!("private_raw={}", raw.display());
    }
}

fn install_ctrlc(stop: Arc<AtomicBool>) -> CliResult<()> {
    ctrlc::set_handler(move || {
        stop.store(true, Ordering::SeqCst);
    })
    .map_err(CliError::from_error)
}

struct QListener {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Drop for QListener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let _ = disable_raw_mode();
    }
}

fn start_q_listener(stop: Arc<AtomicBool>) -> CliResult<Option<QListener>> {
    if !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    enable_raw_mode().map_err(CliError::from_error)?;
    let listener_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        while !listener_stop.load(Ordering::SeqCst) {
            match event::poll(Duration::from_millis(100)) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => match key.code {
                        KeyCode::Char('q') | KeyCode::Char('Q') => {
                            listener_stop.store(true, Ordering::SeqCst);
                            return;
                        }
                        KeyCode::Char('c') | KeyCode::Char('C')
                            if key.modifiers.contains(KeyModifiers::CONTROL) =>
                        {
                            listener_stop.store(true, Ordering::SeqCst);
                            return;
                        }
                        _ => {}
                    },
                    Ok(_) => {}
                    Err(_) => {
                        listener_stop.store(true, Ordering::SeqCst);
                        return;
                    }
                },
                Ok(false) => {}
                Err(_) => {
                    listener_stop.store(true, Ordering::SeqCst);
                    return;
                }
            }
        }
    });
    Ok(Some(QListener {
        stop,
        handle: Some(handle),
    }))
}

