const PHRASES = [
  "こんにちは！",
  "www",
  "888888888888",
  "/big ここ見て",
  "初見です",
  "いいね",
  "うますぎる",
  "待ってた",
  "そのプレイ最高",
  "ゆっくりで大丈夫",
  "配信ありがとう",
  "今日も元気そう",
  "これ好き",
  "ナイス",
  "神プレイ",
  "固定コメントも見て",
  "草",
  "すごい",
  "応援してます",
  "おつかれさま",
];

const AUTHORS = [
  ["demo:user1", "みかん"],
  ["demo:user2", "そら"],
  ["demo:user3", "こまち"],
  ["demo:user4", "ゲスト42"],
  ["demo:user5", "ゆき"],
  ["demo:user6", "あお"],
  ["demo:user7", "なつ"],
  ["demo:user8", "通りすがり"],
  ["demo:user9", "ひかり"],
  ["demo:user10", "ぽん"],
  ["demo:user11", "くろ"],
  ["demo:user12", "まめ"],
];

function makeComment(index, at, text, { superchat = null, kind = "text" } = {}) {
  const [authorId, authorName] = AUTHORS[index % AUTHORS.length];
  return {
    at,
    comment: {
      type: "chat",
      id: `demo:${index + 1}`,
      receivedAt: 0,
      author: {
        id: authorId,
        name: authorName,
        nameColor: null,
        isOwner: false,
        isModerator: false,
        isMember: index % 5 === 0,
        memberMonths: index % 5 === 0 ? 6 + index : null,
      },
      runs: [{ type: "text", text }],
      text,
      superchat,
      membership: null,
      kind,
    },
  };
}

export function buildDemoScript() {
  const first = [
    "こんにちは！",
    "www",
    "888888888888",
    "/big ここ見て",
    "初見です",
  ];
  const script = [];

  for (let i = 0; i < 60; i++) {
    const at = i < first.length ? i * 300 : 1500 + (i - first.length) * 500;
    let text;
    if (i < first.length) text = first[i];
    else if (i === 15) text = "/ue 固定コメント";
    else if (i === 39) text = "/shita 下の固定";
    else if (i === 53) text = "/naka 中央だよ";
    else text = PHRASES[i % PHRASES.length];

    let superchat = null;
    let kind = "text";
    if (i === 8) {
      superchat = { amountText: "¥500", tier: 1, color: "#1565c0" };
      kind = "superchat";
    } else if (i === 27) {
      superchat = { amountText: "¥5,000", tier: 4, color: "#ffd600" };
      kind = "superchat";
    } else if (i === 49) {
      superchat = { amountText: "¥10,000", tier: 7, color: "#e62117" };
      kind = "superchat";
    }

    script.push(makeComment(i, at, text, { superchat, kind }));
  }
  return script;
}

export class MockSource {
  constructor(script = buildDemoScript()) {
    this.script = script;
    this.cursor = 0;
    this.startedAt = null;
  }

  start(now) {
    this.startedAt = now;
    this.cursor = 0;
  }

  tick(now, emit) {
    if (this.startedAt === null) this.start(now);
    const elapsed = Math.max(0, now - this.startedAt);
    while (
      this.cursor < this.script.length
      && this.script[this.cursor].at <= elapsed
    ) {
      const entry = this.script[this.cursor];
      emit({
        ...entry.comment,
        receivedAt: Math.round(now - (elapsed - entry.at)),
      });
      this.cursor += 1;
    }
    return this.cursor >= this.script.length;
  }
}
