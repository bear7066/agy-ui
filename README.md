# agy-ui

繁體中文 · [English](README.en.md) · [MIT](LICENSE)

**agy-ui 是給 Antigravity CLI 用的終端對話介面。** 在專案目錄打開它，就能一邊跟 AI 討論程式碼，一邊查看工具執行結果。要回頭核對先前的提問，可以直接往上捲。隔天再開啟同一個專案，用 `agy-ui --resume` 就能選擇對話，接著做下去。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="agy-ui 的範例對話，展示 git diff 摘要、展開工具結果和接續對話的方式" src="docs/day.svg">
</picture>

*離線示範畫面，使用範例對話。[日間預覽](docs/day.svg) · [夜間預覽](docs/night.svg)*

## 在同一個畫面裡工作

- **讀長對話**　深灰底標出你的提問。回覆中的程式碼用字色區分，沒有逐字色塊。往上翻閱時，新的回覆不會把畫面拉回底部。按 **Ctrl G** 回到最新訊息。
- **查看工具結果**　平時只看工具名稱和執行狀態。按 **Ctrl T** 展開輸出，查看指令結果或檔案差異，再按一次即可收合。
- **編輯中文草稿**　輸入區會依中文字寬和 emoji 換行。貼上多行內容後可以繼續編輯，按 Enter 才送出。
- **接續工作**　按 **Ctrl R** 選擇目前專案的舊對話。已經知道對話 ID 時，可以直接執行 `agy-ui --conversation=ID`。

agy-ui 以 Rust 撰寫，透過 [Agent Client Protocol](https://agentclientprotocol.com/protocol/v1/initialization) 連接本機的 [`agy acp`](https://antigravity.google/docs/ide/extensions/acp/)。介面使用繁體中文，原本的 `agy` 指令可以照常使用。

## 先離線試用

從原始碼建置需要 Rust 1.85 以上和 Make。以下流程已在 Apple Silicon Mac 測試。

```sh
git clone https://github.com/bear7066/agy-ui.git
cd agy-ui
make build
./agy-ui --demo
```

離線示範不會啟動 agy，也不會送出訊息。試著按 **Ctrl T** 展開範例中的 `git diff`，或輸入 `/permission` 預覽權限確認流程。按 **Ctrl D** 離開。

## 連接自己的專案

先使用 Antigravity CLI 的 `agy` 指令登入。在 agy-ui 目錄執行以下指令，確認連線並開啟你信任的工作目錄。

```sh
./agy-ui --check
./agy-ui /path/to/project
```

在 macOS 上可執行 `./安裝.command`，將程式安裝到 `~/.local/bin/agy-ui`。把該目錄加入 `PATH` 後，就能在專案裡直接使用下列指令。

| 要做的事 | 指令 |
| --- | --- |
| 開始對話 | `agy-ui` |
| 列出此目錄的對話 | `agy-ui --resume` |
| 載入指定對話 | `agy-ui --conversation=ID` 或 `agy-ui -r ID` |
| 選擇文字配色 | `agy-ui --theme auto`、`day` 或 `night` |
| 用滑鼠選取文字 | `agy-ui --no-mouse` |
| 建立空白工作階段測試連線 | `agy-ui --check-session` |

請把 `ID` 換成實際的對話代號。`--conversation ID`、`--resume ID` 和 `--resume-id ID` 也可以使用。預設配色 `auto` 沿用終端機前景和 ANSI 色盤。若需要指定 agy 執行檔，可設定 `AGY_UI_BIN` 指向信任的檔案。

## 常用操作

在空白輸入框打 `/`，指令清單會立刻出現在上方。繼續輸入 `mo` 就會看到 `/model`、`/mode`、`/mouse` 等符合的指令。用 ↑ ↓ 選擇，按 Tab 補全或按 Enter 確定。按 Esc 收起清單。

| 按鍵或指令 | 操作 |
| --- | --- |
| Enter / Ctrl J | 送出 / 換行 |
| ↑ / ↓ | 在草稿中移動，或叫回上次輸入 |
| 滾輪、PgUp / PgDn | 捲動對話 |
| `/` 或空白輸入框按 Tab | 開啟指令清單 |
| F1 | 快捷鍵說明 |
| Ctrl N / Ctrl L | 新增對話 / 保留草稿重新連線 |
| `/model`、`/effort`、`/mode` | 選擇 agy 提供的模型、思考程度及權限模式 |
| `/theme`、`/mouse` | 切換文字配色或滑鼠捲動 |
| Esc | 關閉選單、取消目前的權限請求或停止回覆 |
| Ctrl D | 閒置時離開，生成中則先取消該輪 |

## 在 macOS 的 tmux 裡拖選複製

想用滾輪捲動對話，又想直接拖選文字，可以在 Mac 上安裝[這組 tmux 按鍵設定](tmux-copy.command)。在 `agy-ui` 分割窗裡用滑鼠左鍵拖選，放開就會透過 `pbcopy` 寫入 Mac 剪貼簿，按 **⌘V** 即可貼上。

需要 Python 3、正在本機執行的 tmux，以及已啟用 `set -g mouse on` 的 `~/.tmux.conf`。在專案目錄執行以下指令。

```sh
./tmux-copy.command --preview
./tmux-copy.command
./tmux-copy.command --status
```

工具會先備份 `~/.tmux.conf`，再寫入三條拖曳規則。它只會把這三條規則載入目前的 tmux 伺服器。設定會在下次啟動時繼續生效。可用 `./agy-ui --demo` 拖選一行文字，貼到文字編輯器確認。

若已有自訂拖曳按鍵，可參考 `--preview` 的內容手動整合。執行 `./tmux-copy.command --undo` 可移除工具寫入的區塊，並還原三個預設按鍵。一般安裝 `agy-ui` 時不會修改 tmux。

## 權限與資料

agy-ui 只在記憶體中保留目前的對話。登入、模型請求、歷史紀錄和日誌由 agy 管理。當 agy 要求確認時，介面會顯示工具內容，預設選中「取消這次請求」。原有權限規則已允許的操作仍可能自動執行。

目前支援文字對話與基本 Markdown。工具詳細輸出每次更新最多顯示 32,000 個字元。圖片、檔案附件和互動表單尚未整合。

## 開發

`make test` 會執行 Rust 單元測試、離線 ACP 整合測試及終端畫面測試，需要 Clippy、rustfmt 和 Python 3。`make preview` 會用程式的實際輸出重新產生日夜預覽。

本專案為獨立客戶端，採用 [MIT 授權](LICENSE)。
