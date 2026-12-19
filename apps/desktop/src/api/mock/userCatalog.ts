import type { AssetRefs, ItemKind, PoolKind, UserCatalog } from "../types";
import { mockItemAssetRefs } from "../mock-data/common";
import { normalizeName } from "../../components/manual/manualText";

const MOCK_TODAY = "2026-03-20";
const MOCK_OPENED = "2025-04-23";

type ItemRow = [id: string, kind: ItemKind, rarity: number, zhHant: string, zhCn: string, en: string, ja: string];

const ITEMS: ItemRow[] = [
  ["rare_1", "character", 5, "Sigrid", "Sigrid", "Sigrid", "Sigrid"],
  ["mock_five_2", "character", 5, "Nanally", "Nanally", "Nanally", "Nanally"],
  ["rare_item_1", "inventory", 5, "Golden Upgrade Core", "Golden Upgrade Core", "Golden Upgrade Core", "Golden Upgrade Core"],
  ["common_2", "inventory", 3, "Training Log", "Training Log", "Training Log", "Training Log"],
  ["fork_1", "fork", 5, "Rose", "Rose", "Rose", "Rose"],
  ["1003", "character", 5, "早霧", "早雾", "Sakiri", "早霧"],
  ["1004", "character", 5, "安魂曲", "安魂曲", "Lacrimosa", "レクイエム"],
  ["1010", "character", 5, "娜娜莉", "娜娜莉", "Nanally", "ナナリ"],
  ["1023", "character", 5, "白藏", "白藏", "Baicang", "白蔵"],
  ["1039", "character", 5, "法帝婭", "法帝娅", "Fadia", "ファルディーヤ"],
  ["1042", "character", 5, "黑羽", "黑羽", "Blackbird", "クロバネ"],
  ["1052", "character", 5, "潯", "浔", "Hotori", "潯"],
  ["1054", "character", 5, "達芙蒂爾", "达芙蒂尔", "Daffodill", "ダフォディール"],
  ["1055", "character", 5, "九原", "九原", "Jiuyuan", "九原"],
  ["1057", "character", 5, "明音凜", "明音凛", "Akane Rin", "明音凛"],
  ["1071", "character", 5, "卡厄斯", "卡厄斯", "Chaos", "カオス"],
  ["1008", "character", 4, "翳", "翳", "Skia", "翳"],
  ["1019", "character", 4, "薄荷", "薄荷", "Mint", "ミント"],
  ["1020", "character", 4, "哈尼婭", "哈尼娅", "Haniel", "ハニア"],
  ["1021", "character", 4, "埃德嘉", "埃德嘉", "Edgar", "エドガー"],
  ["1033", "character", 4, "阿德勒", "阿德勒", "Adler", "アドレー"],
  ["1070", "character", 4, "海月", "海月", "Aurelia", "海月"],
  ["fork_TigerTally", "fork", 5, "預備備", "预备备", "Ready-Ready", "プリペア"],
  ["fork_GoldWool", "fork", 5, "眾人追尋之物", "众人追寻之物", "What's Desired", "オムニ・デザイア"],
  ["fork_LunarPhase", "fork", 5, "穿過胭紅蜃景", "穿过胭红蜃景", "Blushing Mirage", "紅き蜃気楼"],
  ["fork_Arachne", "fork", 5, "永恆圓舞曲", "永恒圆舞曲", "Eternal Waltz", "永遠のワルツ"],
  ["fork_BitGame", "fork", 5, "引爆全場", "引爆全场", "Blow up the Crowd", "熱狂の渦"],
  ["fork_BlackBook", "fork", 5, "漆黑青春妄想", "漆黑青春妄想", "Youthful Fantasy", "漆黒の青春妄想"],
  ["fork_Kite", "fork", 4, "小心頭頂", "小心头顶", "Watch Your Heads!", "頭上に注意！"],
  ["fork_PaperPlane", "fork", 4, "開始淨空", "开始净空", "Clear Skies", "空域確保開始"],
  ["fork_wuhuakuang", "fork", 4, "被遺忘者", "被遗忘者", "The Forgotten", "忘れられし者"],
  ["fork_yaodao", "fork", 4, "拔刀", "拔刀", "Drawn Blade", "抜刀"],
  ["fork_yuren", "fork", 4, "勿忘傘", "勿忘伞", "Umbrella", "忘れな傘"],
  ["fork_Prokaryon", "fork", 3, "「我們。」", "「我们。」", "Us.", "「私たち」"],
  ["fork_appliance", "fork", 3, "「電音」狂歡", "「电音」狂欢", "\"Real Music\"", "「電音」カーニバル"],
  ["fork_dustbin", "fork", 3, "危險遊戲", "危险游戏", "Dangerous Game", "危険なゲーム"],
  ["fork_nonos", "fork", 3, "成功的第一步", "成功的第一步", "First Step to Success", "成功への第一歩"],
  ["fork_vine", "fork", 3, "笑口常開", "笑口常开", "Be Happy", "いつも笑顔で"],
  ["Dice_ticket_02", "inventory", 4, "迷迭棋子", "迷迭棋子", "Lost Piece", "迷いのコマ"],
  ["Dice_ticket_01", "inventory", 5, "失緯棋子", "失纬棋子", "Warp Piece", "歪みのコマ"],
  ["DiceNormal", "inventory", 5, "捏造骰子", "捏造骰子", "Fabricated Dice", "捏造ダイス"],
  ["Fashion_Glide_1004", "glider", 4, "好柿成雙", "好柿成双", "Tomato Duo", "トマトデュオ"],
];

const PREFIX: Partial<Record<ItemKind, [string, string]>> = {
  character: ["角色·", "角色·"],
  fork: ["弧盤·", "弧盘·"],
  inventory: ["道具·", "道具·"],
  glider: ["滑翔翼·", "滑翔翼·"],
};

type OccurrenceRow = [id: string, pool: PoolKind, from: string, until: string, up: string];

const OCCURRENCES: OccurrenceRow[] = [
  ["Lottery_Nanali@2025-04", "monopoly_limited", "2025-04-23", "2025-05-13", "1010"],
  ["Lottery_Xun@2025-05", "monopoly_limited", "2025-05-07", "2025-06-03", "1052"],
  ["Lottery_AnHunQu@2025-05", "monopoly_limited", "2025-05-28", "2025-06-24", "1004"],
  ["Lottery_Kaesi@2025-06", "monopoly_limited", "2025-06-18", "2025-07-08", "1071"],
  ["Lottery_Sigrid@2025-09", "monopoly_limited", "2025-09-03", "2025-09-30", "rare_1"],
  ["Lottery_AnHunQu@2025-10", "monopoly_limited", "2025-10-01", "2025-10-28", "1004"],
  ["limited_mock@2025-12", "monopoly_limited", "2025-12-03", "2025-12-30", "mock_five_2"],
  ["limited_mock@2026-01", "monopoly_limited", "2026-01-01", "2026-01-28", "rare_1"],
  ["Lottery_HeiYu@2026-02", "monopoly_limited", "2026-02-04", "2026-03-03", "1042"],
  ["Lottery_MingYin@2026-03", "monopoly_limited", "2026-03-04", "2026-03-31", "1057"],
  ["ForkLottery_Nanali@2025-04", "fork_lottery", "2025-04-23", "2025-05-13", "fork_TigerTally"],
  ["ForkLottery_AnHunQu@2025-05", "fork_lottery", "2025-05-28", "2025-06-24", "fork_1"],
  ["ForkLottery_Kaesi@2025-06", "fork_lottery", "2025-06-18", "2025-07-08", "fork_GoldWool"],
  ["ForkLottery_AnHunQu@2025-10", "fork_lottery", "2025-10-01", "2025-10-28", "fork_1"],
  ["ForkLottery_AnHunQu@2026-01", "fork_lottery", "2026-01-01", "2026-01-28", "fork_1"],
  ["ForkLottery_MingYin@2026-03", "fork_lottery", "2026-03-04", "2026-03-31", "fork_LunarPhase"],
];

const POOLS: { pool_kind: PoolKind; label: [string, string, string]; hard_pity: number; standard_five: string[] }[] = [
  { pool_kind: "monopoly_limited", label: ["限定棋盤", "限定棋盘", "Limited Board"], hard_pity: 90, standard_five: [] },
  { pool_kind: "monopoly_standard", label: ["標準棋盤", "标准棋盘", "Standard Board"], hard_pity: 90, standard_five: ["1003", "1023", "1039", "1054", "1055"] },
  { pool_kind: "fork_lottery", label: ["弧盤研募", "弧盘研募", "Arc Research"], hard_pity: 60, standard_five: ["fork_Arachne", "fork_BitGame", "fork_BlackBook"] },
];

function itemAssetRefs(id: string, kind: ItemKind): AssetRefs {
  return mockItemAssetRefs[id] ?? { [kind === "character" ? "portrait" : "icon"]: `/Game/UI/Mock/${id}.${id}` };
}

function localeIndex(locale?: string) {
  return locale === "en" ? 2 : locale === "zh-CN" ? 1 : 0;
}

function mockItemName(id: string, locale?: string) {
  const row = ITEMS.find((item) => item[0] === id);
  if (!row) return id;
  const index = localeIndex(locale);
  const prefix = index === 2 ? "" : (PREFIX[row[1]]?.[index] ?? "");
  return prefix + row[3 + index];
}

export function mockPoolLabels(locale: string | undefined) {
  const index = localeIndex(locale);
  return Object.fromEntries(POOLS.map((pool) => [pool.pool_kind, pool.label[index]])) as Record<PoolKind, string>;
}

export function mockCatalog(locale: string | undefined, gameFrom: Partial<Record<PoolKind, string>>): Omit<UserCatalog, "user"> {
  return {
    today: MOCK_TODAY,
    opened: MOCK_OPENED,
    pools: POOLS.map((pool) => ({
      pool_kind: pool.pool_kind,
      hard_pity: pool.hard_pity,
      game_from: gameFrom[pool.pool_kind] ?? null,
      standard_five: pool.standard_five,
    })),
    occurrences: OCCURRENCES.map(([id, pool, from, until, up]) => ({
      occurrence_id: id,
      pool_kind: pool,
      active_from: `${from} 06:00:00`,
      active_until: `${until} 06:00:00`,
      rate_up_5: [up],
      asset_refs: {},
    })),
    items: ITEMS.map(([id, kind, rarity, ...names]) => ({
      item_id: id,
      name: mockItemName(id, locale),
      search: [...new Set(names.map(normalizeName))],
      rarity,
      item_kind: kind,
      asset_refs: itemAssetRefs(id, kind),
    })),
  };
}
