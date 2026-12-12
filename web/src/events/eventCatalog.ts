import type {
  EventChoiceView,
  AvengerEventKind,
  EventView,
  HiddenSubtype,
  Snapshot,
} from "../types";

export type EventAssetKey =
  | "ambush"
  | "roulette"
  | "lucky_day"
  | "unlucky_day"
  | "hidden_warehouse"
  | "suspicious_contract"
  | "secret_weapon"
  | "twist_of_fate"
  | "supplies"
  | "disposal"
  | "random_burn"
  | "double_burn"
  | "restaurant";

export type EventUiMode =
  | "narrative"
  | "card_select"
  | "probability"
  | "ambush"
  | "auto_result";

export interface EventTheme {
  accent: string;
  glow: string;
  surface: string;
}

export interface EventCatalogEntry {
  key: EventAssetKey;
  eyebrow: string;
  narrative: string;
  ruleSummary?: string;
  uiMode: EventUiMode;
  artLabel: string;
  theme: EventTheme;
}

const DEFAULT_THEME: EventTheme = {
  accent: "#d4af64",
  glow: "rgba(120, 196, 152, 0.24)",
  surface: "rgba(24, 34, 30, 0.92)",
};

const DANGER_THEME: EventTheme = {
  accent: "#e07268",
  glow: "rgba(208, 92, 76, 0.28)",
  surface: "rgba(32, 22, 22, 0.92)",
};

const FLAME_THEME: EventTheme = {
  accent: "#ee9449",
  glow: "rgba(232, 114, 52, 0.28)",
  surface: "rgba(32, 24, 20, 0.92)",
};

const MYSTERY_THEME: EventTheme = {
  accent: "#c59be8",
  glow: "rgba(154, 102, 204, 0.26)",
  surface: "rgba(26, 24, 34, 0.92)",
};

const CATALOG: Record<EventAssetKey, EventCatalogEntry> = {
  ambush: {
    key: "ambush",
    eyebrow: "AMBUSH ENCOUNTER",
    narrative: "전방 안개 너머로 적 부대의 진형이 모습을 드러냈습니다. 지금 교전하거나 우회로를 택해야 합니다.",
    uiMode: "ambush",
    artLabel: "안개 속 적군의 매복 장면",
    theme: DANGER_THEME,
  },
  roulette: {
    key: "roulette",
    eyebrow: "WHEEL OF CHANCE",
    narrative: "황동 톱니로 맞물린 낡은 룰렛이 멈춰 서 있습니다. 바늘이 닿는 자리에 따라 부대의 운명이 갈립니다.",
    uiMode: "probability",
    artLabel: "성공과 실패가 새겨진 황동 룰렛",
    theme: DEFAULT_THEME,
  },
  lucky_day: {
    key: "lucky_day",
    eyebrow: "STROKE OF FORTUNE",
    narrative: "전선 너머에서 흘러온 전술 교본 묶음이 펼쳐집니다. 가장 필요한 전략 한 장을 골라 부대에 편입하세요.",
    uiMode: "card_select",
    artLabel: "금빛 빛을 머금은 전술 카드 다발",
    theme: DEFAULT_THEME,
  },
  unlucky_day: {
    key: "unlucky_day",
    eyebrow: "ILL OMEN",
    narrative: "무너진 성문 앞에서 피할 수 없는 징벌이 앞길을 가로막습니다. 감당할 대가 하나를 스스로 정해야 합니다.",
    uiMode: "narrative",
    artLabel: "불길한 그림자가 드리운 갈림길",
    theme: DANGER_THEME,
  },
  hidden_warehouse: {
    key: "hidden_warehouse",
    eyebrow: "HIDDEN · SEALED VAULT",
    narrative: "덩굴과 돌무더기 뒤에 굳게 닫힌 비밀 창고의 석문이 드러났습니다. 안쪽에서 오래된 유물의 기운이 감돕니다.",
    ruleSummary: "수락하면 미보유 일반 이상 유물 1개를 무작위로 획득합니다.",
    uiMode: "narrative",
    artLabel: "봉인된 고대 창고 입구",
    theme: DEFAULT_THEME,
  },
  suspicious_contract: {
    key: "suspicious_contract",
    eyebrow: "HIDDEN · DARK PACT",
    narrative: "붉은 밀랍 인장이 찍힌 계약서가 탁자 위에 놓여 있습니다. 아군 하나의 희생을 대가로 강력한 유물을 약속합니다.",
    uiMode: "narrative",
    artLabel: "붉은 인장이 찍힌 수상한 계약서",
    theme: MYSTERY_THEME,
  },
  secret_weapon: {
    key: "secret_weapon",
    eyebrow: "HIDDEN · ARMORY",
    narrative: "전쟁 이전의 비밀 병기창이 열렸습니다. 화로 위에서 벼려진 장비가 무작위 아군 하나를 새로운 단계로 이끕니다.",
    uiMode: "narrative",
    artLabel: "빛나는 비밀 무기가 놓인 제단",
    theme: DEFAULT_THEME,
  },
  twist_of_fate: {
    key: "twist_of_fate",
    eyebrow: "HIDDEN · TWIST OF FATE",
    narrative: "균형을 잃은 모래시계가 거꾸로 돌아갑니다. 손을 대면 자금, 덱, 부대 중 하나가 예측할 수 없는 방향으로 바뀝니다.",
    uiMode: "narrative",
    artLabel: "뒤집히는 운명의 모래시계",
    theme: MYSTERY_THEME,
  },
  supplies: {
    key: "supplies",
    eyebrow: "SUPPLY CACHE",
    narrative: "버려진 보급 마차 곁에 자물쇠가 느슨해진 보급 상자가 남아 있습니다. 안을 열어 지금 필요한 물자를 확인하세요.",
    uiMode: "probability",
    artLabel: "보급품이 담긴 묵직한 목재 상자",
    theme: DEFAULT_THEME,
  },
  disposal: {
    key: "disposal",
    eyebrow: "CARD INCINERATION",
    narrative: "타오르는 소각로 앞에서 덱을 정리할 수 있습니다. 지금 불필요해진 전술 카드 한 장을 대가 없이 비워내세요.",
    uiMode: "card_select",
    artLabel: "전술 카드를 태우는 소각로",
    theme: FLAME_THEME,
  },
  random_burn: {
    key: "random_burn",
    eyebrow: "WILDFIRE INCINERATION",
    narrative: "예고 없이 솟구친 불길이 덱을 훑고 지나갑니다. 불꽃이 지목한 카드 한 장이 영구히 재로 변합니다.",
    uiMode: "auto_result",
    artLabel: "무작위 카드를 삼키는 화염",
    theme: FLAME_THEME,
  },
  double_burn: {
    key: "double_burn",
    eyebrow: "TWIN INCINERATION",
    narrative: "이중 화로가 덱을 가볍게 비울 기회를 내어줍니다. 서로 다른 카드 두 장을 고르면 함께 불길에 던져집니다.",
    uiMode: "card_select",
    artLabel: "나란히 타오르는 두 장의 카드",
    theme: FLAME_THEME,
  },
  restaurant: {
    key: "restaurant",
    eyebrow: "QUIET TAVERN",
    narrative: "모닥불 냄새가 배어 나오는 작은 식당의 문이 열려 있습니다. 따뜻한 식사 한 끼가 병사들의 굶주림을 씻어냅니다.",
    uiMode: "narrative",
    artLabel: "따뜻한 김이 피어오르는 작은 식당",
    theme: DEFAULT_THEME,
  },
};

export function eventAssetKey(
  kind: AvengerEventKind,
  subtype: HiddenSubtype | null,
): EventAssetKey {
  if (kind === "hidden" && subtype) {
    return subtype;
  }
  return kind === "hidden" ? "twist_of_fate" : kind;
}

export function getEventMeta(
  kind: AvengerEventKind,
  subtype: HiddenSubtype | null,
): EventCatalogEntry {
  return CATALOG[eventAssetKey(kind, subtype)];
}

export function gradeLabel(grade: EventView["grade"]): string {
  return { common: "일반", danger: "위험", rare: "희귀" }[grade];
}

export function disabledChoiceReason(
  event: EventView,
  choice: EventChoiceView,
  state: Snapshot,
): string | null {
  if (!choice.disabled) return null;
  if (event.kind === "unlucky_day") {
    if (choice.id === "gold" && state.gold <= 0) {
      return "보유 골드가 0골드여서 잃을 골드가 없습니다.";
    }
    if (choice.id === "threshold") {
      return "죽음의 문턱 표식을 부여할 생존 비로얄 기물이 없습니다.";
    }
    if (choice.id === "penalty") {
      return "다음 전투 자원 페널티가 이미 예약되어 있습니다.";
    }
  }
  if (
    event.kind === "double_burn" &&
    choice.card_id !== null &&
    event.burn?.selected.some((item) => item.id === choice.card_id)
  ) {
    return "이미 첫 번째 소각 대상으로 선택된 카드입니다.";
  }
  if (choice.card_id !== null) {
    return "현재 덱에서 선택할 수 없는 카드입니다.";
  }
  return "현재 조건을 충족하지 않아 선택할 수 없습니다.";
}
