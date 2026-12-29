#!/bin/zsh -f
set -eu
setopt PIPE_FAIL
root=$(cd "$(dirname "$0")" && pwd -P)
source_bin="$root/agy-ui"
bin_dir="$HOME/.local/bin"
dest="$bin_dir/agy-ui"
if [[ "$#" -gt 1 || ( "$#" = 1 && "$1" != --check-session ) ]]; then
    print -u2 "用法：安裝.command [--check-session]"
    exit 2
fi
[[ -f "$source_bin" && -x "$source_bin" ]] || { print -u2 "找不到可執行的 agy-ui"; exit 1; }
"$source_bin" --version
mkdir -p "$bin_dir"
if [[ -L "$dest" || ( -e "$dest" && ! -f "$dest" ) ]]; then
    print -u2 "已保留既有路徑 $dest，請直接執行 $source_bin"
    exit 1
fi
if [[ -e "$dest" ]] && ! cmp -s "$source_bin" "$dest"; then
    if [[ ! -f "$bin_dir/.agy-ui-installed" ]] || [[ "$(shasum -a 256 < "$dest" | cut -d' ' -f1)" != "$(cat "$bin_dir/.agy-ui-installed")" ]]; then
        print -u2 "既有的 $dest 來源不同或已修改，未覆蓋。"
        exit 1
    fi
    backup=$(mktemp "$dest.previous.XXXXXX")
    cp -p "$dest" "$backup"
    print "已備份 $backup"
fi
if ! cmp -s "$source_bin" "$dest"; then
    temp=$(mktemp "$bin_dir/.agy-ui.XXXXXX")
    trap '[[ -z "$temp" || ! -f "$temp" ]] || rm -f "$temp"' EXIT
    /usr/bin/install -m 755 "$source_bin" "$temp"
    cmp -s "$temp" "$source_bin"
    mv -f "$temp" "$dest"
    temp=""
fi
mark=$(mktemp "$bin_dir/.agy-ui-version.XXXXXX")
shasum -a 256 < "$dest" | cut -d' ' -f1 > "$mark"
mv -f "$mark" "$bin_dir/.agy-ui-installed"
print "已安裝 $dest"
print "到工作目錄執行 agy-ui。原本的 agy 指令不變。"
if [[ "$#" = 1 ]]; then
    print "將建立空白工作階段測試連線，不傳送提示詞。"
    if "$dest" --check-session --cwd "$root"; then
        result=ok
    else
        result=failed
    fi
    result_file=$(mktemp "$root/.session.XXXXXX")
    print -r -- "$result" > "$result_file"
    mv -f "$result_file" "$root/.session-check"
    [[ "$result" = ok ]] || exit 1
else
    "$dest" --check
fi
