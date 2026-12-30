# agy-ui

繁體中文 · [English](README.en.md) · [MIT](LICENSE)

**agy-ui 是給 Antigravity CLI 用的終端對話介面。** 在專案目錄打開它，就能一邊跟 AI 討論程式碼，一邊查看工具執行結果。要回頭核對先前的提問，可以直接往上捲。隔天回到同一個專案，執行 `agy-ui --last` 直接接續上次的工作。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="agy-ui 的範例對話，展示 git diff 摘要、展開工具結果和接續對話的方式" src="docs/day.svg">
</picture>

*離線示範畫面，使用範例對話。[日間預覽](docs/day.svg) · [夜間預覽](docs/night.svg) · [對話清單](docs/sessions.svg) · [程式碼上色](docs/code.svg) · [Git 差異](docs/diff.svg)*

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

離線示範不會啟動 agy，也不會送出訊息。按 **Ctrl R** 選第二段範例對話，試試 `/copy` 和 `/diff`。試著按 **Ctrl T** 展開範例中的 `git diff`，或輸入 `/permission` 預覽權限確認流程。按 **Ctrl D** 離開。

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
| 接續此目錄上次使用的對話 | `agy-ui --last` |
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

## 搜尋、接續和複製

**Ctrl R** 開啟目前目錄的對話清單。輸入關鍵字篩選已載入的標題、別名或 ID。**Ctrl P** 收藏或取消收藏，**Ctrl E** 編輯本機別名，清空後按 Enter 還原。需要較早的對話時，選「載入更多對話」。`--last` 會以專案目錄為單位，記住最近一次載入或送出訊息的對話。

| 操作 | 用法 |
| --- | --- |
| 搜尋目前對話 | `/find` 或 F2，輸入關鍵字後按 Enter 跳轉。`/find 測試` 直接跳到最新一則符合的訊息，包含工具輸出。 |
| 繼續搜尋 | F3 下一則，Shift F3 上一則，Esc 取消反白，Ctrl G 回到底部。 |
| 複製 | Ctrl Y 複製最新回覆，`/copy` 或 F4 可選整段回覆、程式碼區塊或工具輸出。 |
| 檢查程式碼 | `/diff` 或 F5 查看 Git 已追蹤檔案的變更統計和差異。Tab 切換工作區和暫存區，↑ ↓ 或 PgUp / PgDn 捲動。每次最多預覽 512 KiB。 |
| 匯出 Markdown | `/export` 以時間命名，或 `/export 工作紀錄.md` 指定新檔。預設寫在工作目錄，已有檔案會保留。 |

## 貼上截圖與排隊

在 Mac 上複製截圖，回到 agy-ui 按 **Ctrl V** 或輸入 `/paste`。也可以輸入 `/image 圖片路徑`，支援 PNG、JPEG、GIF 和 WebP。單則最多四張，每張 8 MiB。附件會留在草稿，按 **Ctrl X** 或 `/detach` 移除最後一張，按 **Enter** 才送出。圖片輸入需要 agy 在連線時回報支援。一般文字仍用終端機的貼上快捷鍵。

生成回覆時按 Enter，訊息就會排進同一段對話，上一輪正常完成後依序送出。`/queue` 或 F6 可檢查或移除待送項目。取消、失敗或斷線時會暫停，回到原對話後選「繼續送出」。最多排隊 12 則，待送圖片合計上限 32 MiB。關閉程式會丟棄未送出的內容。

## 個人偏好與狀態列

`/settings` 可切換日夜配色、滑鼠、工具展開、程式碼上色、圓角輸入框和通知，也能自訂 F2、F4、F5、F6。程式碼區塊標註 Python、Rust、Shell、JavaScript 等語言時會做基本語法上色。底部顯示模型、目前分支和工作狀態。agy 提供用量時會顯示 Context 百分比，窄視窗會精簡資訊。

`/notify` 開啟或關閉背景提示，預設關閉。切換到同一個 tmux session 的其他視窗或分割窗時，提示會標出原視窗與分割窗編號，以及回覆完成、失敗或等待確認等狀態，聊天內容會保持私密。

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

登入、模型請求、對話紀錄和日誌由 agy 管理。權限視窗預設選中「取消這次請求」。原有權限規則已允許的操作仍可能自動執行。

本機 `~/.config/agy-ui/config.json` 會記錄偏好、目錄、對話 ID、收藏和自訂別名。設定了 `XDG_CONFIG_HOME` 時會改用該目錄。聊天文字與圖片不寫入此檔。`--demo` 不會儲存偏好，複製與匯出仍會操作本機剪貼簿與檔案。

匯出的 Markdown 包含目前載入的訊息及工具輸出，分享前請檢查敏感資訊。圖片只保留文字標記。工具輸出每次更新最多保留 32,000 個字元。一般檔案附件和互動表單尚未整合。

## 開發

`make test` 會執行 Rust 單元測試、離線 ACP 整合測試及終端畫面測試，需要 Clippy、rustfmt、Git 和 Python 3。`make preview` 會用程式的實際輸出重新產生日夜預覽。

本專案為獨立客戶端，採用 [MIT 授權](LICENSE)。
