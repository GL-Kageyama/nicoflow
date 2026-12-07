# NicoFlow

YouTube Live のコメントを、OBS のブラウザソース上でニコニコ風に流す Windows / macOS 向けデスクトップアプリです。

現在は M0 の描画エンジンを実装しています。ビルド不要の HTML / CSS / JavaScript で動作し、OBS 内蔵ブラウザと通常のブラウザで同じ描画を使います。

## 開発

```bash
node --test overlay/
python3 -m http.server 8000
```

ブラウザで次の URL を開きます。

- デモ: <http://127.0.0.1:8000/overlay/?demo=1>
- 性能計測: <http://127.0.0.1:8000/overlay/?bench=1>

## ライセンス

MIT
