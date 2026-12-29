# agy-ui

繁體中文 · [English](README.en.md) · [MIT](LICENSE)

在 Kitty 和 tmux 裡使用的 Antigravity 終端前端，以 Rust 撰寫。由本機的 `agy acp` 負責模型、工具和工作階段。原來的 `agy` 仍可單獨使用。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="agy-ui 離線範例，展示中文對話、提問框和工具狀態" src="docs/day.svg">
</picture>

## 開始使用

已在 Apple Silicon Mac、Kitty 和 Antigravity CLI 1.6.5 測試。從原始碼建置需要 Rust 1.85 以上和 Make。正式連線前先用原本的 `agy` 登入。

```zsh
git clone https://github.com/bear7066/agy-ui.git
cd agy-ui
make build
./agy-ui --demo
```

按 Ctrl D 離開預覽。若已經有編譯好的 `agy-ui`，可直接在程式所在資料夾安裝。

```zsh
./安裝.command --check-session
```

安裝工具會將程式放在 `~/.local/bin/agy-ui`，保留 `agy`、Kitty 與 tmux 的設定。使用 `--check-session` 會在前端專案目錄開一個空白工作階段並要求關閉，過程不送出提示詞。驗證結果記在本資料夾的 `.session-check`，只包含 `ok` 或 `failed`。省略此旗標就只檢查 ACP 交握。

安裝後在你信任的專案目錄執行 `agy-ui`。如果找不到指令，請改用 `~/.local/bin/agy-ui`。也可直接使用建置後的 `./agy-ui` 指定工作目錄。

| 指令 | 用途 |
| --- | --- |
| `agy-ui --demo` | 離線預覽，不啟動 agy。送出 `/permission` 會模擬一次權限確認 |
| `agy-ui ~/work/demo` | 指定現有專案目錄 |
| `agy-ui --resume` | 選擇目前目錄的舊對話 |
| `agy-ui --conversation=ID` | 直接載入指定的對話，亦可用 `--conversation ID`、`-r ID`、`--resume ID` 或 `--resume-id ID` |
| `agy-ui --no-mouse` | 將滑鼠交還終端機，方便選取文字 |
| `agy-ui --check` | 驗證 ACP 交握 |
| `agy-ui --check-session` | 驗證能否建立工作階段，不傳送提示詞 |

## 在對話中

| 按鍵或指令 | 操作 |
| --- | --- |
| Enter、Ctrl J | 送出、換行。貼上多行後仍需按 Enter 確認 |
| ↑ / ↓ | 多行移動，或找回上次輸入 |
| Ctrl A / E、Ctrl U / K、Ctrl W | 行首或行尾、向前或向後刪到行邊界、刪除前一詞 |
| 滾輪、PgUp / PgDn、Ctrl G | 捲動、翻頁、回到最新訊息 |
| Tab、`/help` | 開啟指令選單、檢視快捷鍵 |
| Ctrl R、Ctrl N、Ctrl L | 接續舊對話、新增對話、重新連線 |
| Ctrl T | 展開或收合已收到的工具輸出和差異內容 |
| `/model`、`/effort`、`/mode` | 選擇 agy 在目前工作階段提供的模型、思考程度和權限模式 |
| `/theme`、`/mouse` | 切換文字配色、切換滑鼠捲動 |
| Esc | 關閉選單、取消目前的權限請求，或停止生成 |
| Ctrl D、`/quit` | 結束程式。正在生成時 Ctrl D 會先取消該輪 |

收到權限請求時會列出工具內容與 agy 提供的選項，預設選中「取消這次請求」。用上下鍵及 Enter 決定，長內容可用 PgUp / PgDn 查看。請留意「允許一次」和「持續允許」的差別。原本 agy 規則已允許的動作仍可能自動執行。

## 顯示與資料

- 用相同的深灰色卡片顯示新舊提問。文字回覆、行內程式碼與數字採用字色或字重，不會增加獨立色塊。程式直接負責排版，沒有套用 Kitty 的 agy 顯示腳本。
- 預設配色 `auto` 會讀取 `~/.config/kitty/kitty-daylight/switcher/active.json`，逾時則參照同目錄的 `schedule.json`。保留 Kitty 背景照片。可加 `--theme day` 或 `--theme night` 指定字色。
- 前端沒有對話資料庫，不寫入輸入歷史或提示詞。模型服務、登入資料與 agy 自己的對話紀錄、日誌和工作區規則由 agy 管理。可用 `AGY_UI_BIN` 指向信任的 agy 執行檔。
- 第一版支援文字對話及基本 Markdown，工具詳細輸出每次最多顯示 32,000 個字元。圖片、檔案附件、圖形化表單與完整編輯器功能尚未整合。模型和舊對話以 ACP 伺服器提供的清單為準。
- 若交握成功但無法開啟工作階段，先在一般 Kitty 視窗檢查 `agy` 能否登入，再執行 `agy-ui --check-session`。受限環境可能禁止 agy 語言伺服器在本機開啟連接埠。

## 開發與移除

```zsh
make test
make preview
```

`make build` 需要 Rust 和 Cargo。測試另用 Python 3，`make test-kitty` 會使用本機 Kitty 解析真實終端畫面。測試伺服器只會收發預設的合成資料。

若要移除全域指令，只需刪除本工具安裝的 `~/.local/bin/agy-ui` 和 `~/.local/bin/.agy-ui-installed`。保留 `~/.local/bin/agy` 和既有設定。

本專案為獨立客戶端，以 [MIT](LICENSE) 授權。參考 [Google 的 ACP 說明](https://antigravity.google/docs/ide/extensions/acp/) 與 [ACP v1 規格](https://agentclientprotocol.com/protocol/v1/initialization)。
