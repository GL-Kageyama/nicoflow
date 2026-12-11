# NicoFlow Windows 11 導入・運用ガイド 編集素材

このフォルダにはPDF本体の編集素材を格納しています。

- `html/guide.html`: A4印刷用の原稿。Chrome headlessでPDFへ変換できます。
- `screens-annotated/`: 赤枠、番号、矢印、秘密情報マスクを追加した画面です。
- `../USER_GUIDE_PDF_PLAN.md`: 制作計画、撮影一覧、Blocked項目、制作結果です。

PDF本体は `../pdf/NicoFlow_Windows11_Beginner_Guide.pdf` です。

## 再生成例

```powershell
& "C:\Program Files\Google\Chrome\Application\chrome.exe" `
  --headless=new `
  --disable-gpu `
  --no-sandbox `
  --allow-file-access-from-files `
  --print-to-pdf-no-header `
  --print-to-pdf="..\pdf\NicoFlow_Windows11_Beginner_Guide.pdf" `
  "file:///<このフォルダの絶対パス>/html/guide.html"
```

再生成後は全ページをPNGへ描画し、文字切れ、画像欠落、秘密情報の写り込みを確認してください。
