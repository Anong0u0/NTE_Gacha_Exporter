impl ProtocolAssembler {
    pub(crate) fn add_blocks(&mut self, blocks: impl IntoIterator<Item = ParsedBlock>) {
        for block in blocks {
            self.add_block(block);
        }
        self.refresh_rows();
    }

    #[cfg(any(windows, test))]
    pub(crate) fn add_blocks_with_update(
        &mut self,
        blocks: impl IntoIterator<Item = ParsedBlock>,
    ) -> AssemblerUpdate<'_> {
        self.refresh_rows();
        let previous_len = self.rows.ordered().len();
        let mut changed = false;
        for block in blocks {
            changed |= self.add_block(block);
        }
        let (rows, new_rows) = if !changed {
            (CaptureRows::Unchanged, Cow::Borrowed(&[][..]))
        } else if self.rows.dirty {
            // Earlier blocks in this batch may already have extended the previous snapshot.
            let previous = self.rows.merged.take();
            self.refresh_rows();
            let before = previous.as_deref().unwrap_or(&self.rows.data);
            let delta = new_prefix_rows(&before[..previous_len], self.rows.ordered());
            (CaptureRows::Replace(self.rows.ordered()), Cow::Owned(delta))
        } else {
            let delta = appended_rows(self.rows.ordered(), previous_len);
            (
                CaptureRows::Append(&self.rows.ordered()[previous_len..]),
                Cow::Borrowed(delta),
            )
        };
        AssemblerUpdate {
            rows,
            new_rows,
            row_count: self.rows.ordered().len(),
        }
    }

    pub fn add_block(&mut self, block: ParsedBlock) -> bool {
        let Some(envelope) = block.envelope else {
            return self.add_legacy_block(block);
        };

        let key = envelope.stream_key;
        let stream = self.streams.entry(key.clone()).or_insert_with(|| {
            self.order.push(key.clone());
            StreamState {
                generations: Vec::new(),
            }
        });
        if stream.generations.is_empty() {
            stream.start_generation();
        }
        let index = envelope.segment_index;
        let current = stream.generations.last().expect("generation exists");
        let append = self.order.last() == Some(&key)
            && stream.generations.len() == 1
            && current
                .segments
                .last_key_value()
                .is_none_or(|(&last, _)| last < index);
        if let Some(existing) = current.segments.get(&index) {
            if existing.record_type == block.record_type
                && self.rows.data[existing.rows.clone()]
                    .iter()
                    .map(row_signature::<&str>)
                    .eq(block.rows.iter().map(row_signature::<&str>))
            {
                return false;
            }
            stream.start_generation();
        }
        let generation = stream.generations.last_mut().expect("generation exists");
        let mut rows = block.rows;
        for row in &mut rows {
            row.source.generation_index = Some(generation.index);
        }
        generation.segments.insert(
            index,
            Segment {
                record_type: block.record_type,
                rows: self.rows.push(rows, append),
            },
        );
        true
    }

    #[cfg(any(windows, test))]
    pub fn rows(&mut self) -> &[ParsedRow] {
        self.refresh_rows();
        self.rows.ordered()
    }

    pub(crate) fn finish(mut self) -> (Vec<ParsedRow>, Vec<ParseWarning>) {
        self.refresh_rows();
        (
            self.rows.merged.unwrap_or(self.rows.data),
            self.warnings.messages,
        )
    }

    fn refresh_rows(&mut self) {
        if !self.rows.dirty {
            return;
        }
        let mut rows = Vec::new();
        for key in &self.order {
            if key == "__legacy__" {
                for range in &self.legacy_rows {
                    rows.extend_from_slice(&self.rows.data[range.clone()]);
                }
            } else if let Some(stream) = self.streams.get(key) {
                rows.extend(stream.assemble(key, &self.rows.data, &mut self.warnings));
            }
        }
        self.rows.merged = Some(rows);
        self.rows.dirty = false;
    }

    fn add_legacy_block(&mut self, block: ParsedBlock) -> bool {
        if !self
            .legacy_blocks
            .insert(block_signature(block.record_type, &block.rows))
        {
            return false;
        }
        if self.legacy_rows.is_empty() {
            self.order.push("__legacy__".to_string());
        }
        let append = self.order.last().is_some_and(|key| key == "__legacy__");
        self.legacy_rows.push(self.rows.push(block.rows, append));
        true
    }
}

impl RowStore {
    #[cfg(any(windows, test))]
    fn ordered(&self) -> &[ParsedRow] {
        self.merged.as_deref().unwrap_or(&self.data)
    }

    fn push(&mut self, rows: Vec<ParsedRow>, append: bool) -> Range<usize> {
        let start = self.data.len();
        self.dirty |= !append;
        if !self.dirty
            && let Some(merged) = &mut self.merged
        {
            merged.extend_from_slice(&rows);
        }
        self.data.extend(rows);
        start..self.data.len()
    }
}

impl StreamState {
    fn assemble(
        &self,
        key: &str,
        data: &[ParsedRow],
        warnings: &mut AssemblyWarnings,
    ) -> Vec<ParsedRow> {
        let mut result_rows = Vec::new();
        let mut result_max_segment: Option<u32> = None;

        for generation in &self.generations {
            if generation.segments.is_empty() {
                continue;
            }
            let generation_rows = generation
                .segments
                .values()
                .flat_map(|segment| &data[segment.rows.clone()])
                .cloned()
                .collect::<Vec<_>>();
            let generation_min = *generation.segments.keys().next().expect("nonempty");
            let generation_max = *generation.segments.keys().next_back().expect("nonempty");

            if result_rows.is_empty() {
                result_rows = generation_rows;
                result_max_segment = Some(generation_max);
                continue;
            }

            if generation_min == 0 {
                if result_max_segment.is_none_or(|max| generation_max >= max) {
                    result_rows = generation_rows;
                    result_max_segment = Some(generation_max);
                    continue;
                }
                if let Some(merged) = partial_snapshot_merge(&generation_rows, &result_rows) {
                    result_rows = merged;
                } else {
                    warnings.warn_generation(
                        data,
                        "ambiguous_snapshot_merge",
                        format!("{key}: partial snapshot cannot be merged safely"),
                        generation,
                    );
                }
                continue;
            }

            if result_max_segment.is_some_and(|max| generation_min > max) {
                result_rows.extend(generation_rows);
                result_max_segment = Some(generation_max);
                continue;
            }

            warnings.warn_generation(
                data,
                "ambiguous_snapshot_merge",
                format!("{key}: non-zero snapshot reset cannot be merged safely"),
                generation,
            );
        }

        result_rows
    }
}

impl AssemblyWarnings {
    fn warn_generation(
        &mut self,
        data: &[ParsedRow],
        code: &str,
        message: String,
        generation: &Generation,
    ) {
        let Some(row) = generation
            .segments
            .values()
            .next()
            .and_then(|segment| data[segment.rows.clone()].first())
        else {
            return;
        };
        let key = (
            code.to_string(),
            row.source.stream_key.clone().unwrap_or_default(),
            generation.index,
        );
        if !self.keys.insert(key) {
            return;
        }
        self.messages.push(ParseWarning {
            code: code.to_string(),
            message,
            session: Some(row.source.session),
            line: Some(row.source.line),
            packet_index: Some(row.source.packet_index),
            view: Some(row.source.view.clone()),
        });
    }
}

#[cfg(any(windows, test))]
pub(crate) struct AssemblerUpdate<'a> {
    pub(crate) rows: CaptureRows<'a>,
    pub(crate) new_rows: Cow<'a, [ParsedRow]>,
    pub(crate) row_count: usize,
}

impl StreamState {
    fn start_generation(&mut self) {
        self.generations.push(Generation {
            index: self.generations.len() as u32,
            segments: BTreeMap::new(),
        });
    }
}

