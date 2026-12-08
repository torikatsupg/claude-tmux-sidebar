# claude-tmux-sidebar

[English](README.md) | [日本語](README.ja.md)

tmux で Claude Code を何本も並行して動かしていると、どれが承認待ちで、どれがもう終わったのか、すぐに見失います。claude-tmux-sidebar は tmux の全ウィンドウの左側にサイドバーを出し、全 tmux セッションとその中で動いている [Claude Code](https://claude.com/claude-code) セッションを、状態つきでリアルタイムに一覧表示します。

![デモ: サイドバーに並ぶ Claude Code セッションの 1 つが黄色（承認待ち）に変わり、サイドバーで Enter を押してそこへ移動する様子](docs/demo.gif)

- どの Claude が作業中か、承認待ちか、終わったかが一目で分かります。
- `Enter` かクリックでそのセッションへ移動できます。`prefix + C-n` なら、完了・承認待ちの次の Claude へ直接飛べます。
- Claude が動いていない tmux セッションも表示するので、セッション切り替えにも使えます。

## クイックスタート

1. [TPM](https://github.com/tmux-plugins/tpm) を使う場合、`~/.tmux.conf` に次の行を追記して `prefix + I` を押します:

   ```tmux
   set -g @plugin 'torikatsupg/claude-tmux-sidebar#v0.15.0'
   ```

2. Claude Code の中で hook を入れ、起動済みの Claude Code を再起動します:

   ```
   /plugin install tmux-sidebar --marketplace torikatsupg/claude-tmux-sidebar
   ```

`prefix + b` でサイドバーが開きます。ほかの入れ方は [インストール](#インストール) を参照してください。

## 状態表示

![各状態のセッションを表示したサイドバー](docs/screenshot-ja.svg)

| 表示 | 状態 | どんなとき |
|---|---|---|
| ⠹ (緑) | 稼働中 | Claude が作業中、またはバックグラウンドで起動したサブエージェント・shell がまだ動いている |
| ◆ (黄) | 承認待ち・質問待ち | Claude が承認を求めている、または質問している |
| ✓ (水色) | 完了 | ターンが終わり、動いているものが残っていない |
| ○ (灰) | 待機 | 起動直後、または 60 秒入力がない |

各セッションにはディレクトリと git ブランチを表示し、右側に使用中のツールとその状態になってからの経過時間を表示します。下の行には Claude Code がペインに付けたタイトル（先頭の状態記号は除きます）と context window の使用率を表示します（50% から黄色、80% から赤）。タイトルが無いとき（まだ付いていない、記号だけ、仮の `Claude Code`、`CLAUDE_CODE_DISABLE_TERMINAL_TITLE` を設定している）と、tmux の外のセッションでは、代わりに最後に送ったプロンプトを出します。行に何をどの順で出すかは `@cts_line*` で変えられます（[行の部品](#行の部品)を参照）。既定の階層（`@cts_label auto`）では、ウィンドウ番号は行ではなくウィンドウの見出しに出ます。平らな一覧（`@cts_label dir`）では、その tmux セッションにウィンドウが 2 つ以上あるとき行の先頭に付き（`1:api`）、`@cts_label window` では常に付きます。今いるウィンドウの行は、背景を少し明るくして示します。その行にカーソルがあるときは、代わりに名前をアクセントの色で出します（行にウィンドウ番号があるときは、番号だけです）。

## 操作

| キー | 動作 |
|---|---|
| `prefix + b` | サイドバーを開いてフォーカス（全ウィンドウ）。開いていればフォーカス、フォーカス中なら閉じる |
| `prefix + B` | ポップアップで一覧（選択するとジャンプして閉じる） |
| `prefix + C-n` / `prefix + C-p` | 次 / 前の完了・承認待ちの Claude へ移動 |
| `j` / `k` / `g` / `G` | 選択移動 |
| `n` / `p` | 次 / 前の完了・承認待ちの Claude を選択 |
| `Enter` / クリック | そのペイン（ウィンドウ行ならそのウィンドウ、セッション行ならその tmux セッション）へ移動 |
| `Space` | `@cts_preview popup` のとき、選択行のペインをポップアップで表示（`Escape` で閉じる）。既定のキーで、`@cts_preview_key` で変えられる |
| `q` | 閉じる |

セッション・ウィンドウ・ペインは tmux と同じ順に並びます。選択行は今フォーカスしているペインに追従します。

サイドバーにフォーカスがあるときは、一覧の下に選択行のセッションの状況を出します。移動する前に、そのセッションが何を必要としているかを確かめられます。上の線には行の名前（`セッション/名前`）が入り、色は tmux の `pane-border-style` に合わせます。中身は状態で変わります。

- ◆ 承認待ち: Claude が求めていること（`Bash: <コマンド>`、`Edit: <ファイル>`、`AskUserQuestion` なら質問文）を折り返して出します。セッションの transcript から読みます。下に余りがあれば、ほかの行も続けて出します。
- ⠹ 実行中: 使っているツールと主な入力、動いているサブエージェント（種類・説明・経過時間）を出します。種類を指定せずに起動したサブエージェントは、Claude Code と同じく `general-purpose` と出します。バックグラウンドのシェルやモニターは、始まりも終わりも hook で届かず一覧が古くなるので出しません。高さが足りなければ下の行から省き、数（`サブエージェント 2`）だけ残します。
- ✓ 完了 / ○ 待機: Claude の最後の返答の末尾（コードフェンスと見出しの `#` は省きます）。その返答より新しい Claude Code のセッション recap があれば、返答の代わりに recap を出します（recap は Claude Code の Session recap の設定が有効なときに作られ、形式が変わりうる transcript から読みます。recap が無いときや読めないときは返答を出します）。そのあとに、まだ動いているサブエージェント、最終行に作業ツリーの変更の要約 `± +128 -14 (3 ファイル)` を出します。返答は高さが足りなくても末尾の 2 行は残します。要約は `git diff --shortstat HEAD` なので、未追跡のファイルは数えません。同じリポジトリで別の Claude セッションも動いているときは、そのセッションだけの変更ではないので `共有` を付けます。同じリポジトリかどうかは `git rev-parse --show-toplevel` のトップディレクトリで比べ、リポジトリの外では同じディレクトリのときだけ同じとみなします。Claude Code の `--worktree` などのワークツリーは別のリポジトリとして扱います。

Claude のいないウィンドウの行では、そこで動いているコマンド、ディレクトリ、ブランチ、変更の要約を出します。出すものが無い行は省きます。フォーカスが無いときは選択行が今いるペインに追従しているので、一覧が今までどおり全体を使います。表示はカーソルについて切り替わり、一覧と同じ間隔で更新します。`git` は 10 秒に 1 回まで、ディレクトリが変わったときはすぐ動かします。高さはサイドバーの 3 分の 1 まで（10 行まで）で、サイドバーが低すぎるときは出しません。一覧が収まらなければ、その上でスクロールします。承認待ちのセッションは、一覧の 2 行目にもタイトルの代わりに求めていることを出します。

## 設定

`~/.tmux.conf` の、プラグインを読み込む行（`run '~/.tmux/plugins/tpm/tpm'`）より**前**に書きます。

```tmux
set -g @cts_width 34          # サイドバー幅
set -g @cts_toggle_key b      # 複数指定可（空白区切り）
set -g @cts_popup_key B
set -g @cts_next_key C-n
set -g @cts_prev_key C-p
set -g @cts_default off       # tmux 起動時に開いておくか
set -g @cts_lang ja           # en / ja
set -g @cts_help on           # 下端のキー操作ヘルプを表示
set -g @cts_preview pane      # 選択行のペインのプレビュー: pane（一覧の下）/ popup（キーで開く）/ off
set -g @cts_preview_key Space # popup のキー: Space か、一覧で使っていない 1 文字
set -g @cts_label auto        # 行の並べ方: auto（セッション > ウィンドウ > Claude）/ dir（平ら）/ window（#I:#W）
set -g @cts_single_window inline  # auto のとき、セッションに 1 つだけの名前付きウィンドウ: inline / lines
set -g @cts_all_windows off   # Claude のいないウィンドウも一覧に出す
set -g @cts_indent 1          # 階層ごとの字下げ（空白の数）: 0〜4
set -g @cts_line1_left 'icon name branch'  # 行に出す部品（下の「行の部品」を参照）
set -g @cts_notify off        # 承認待ち・完了になったときの通知: off / tmux / os / all
set -g @cts_hook_index 77     # tmux hook 配列のインデックス（衝突時のみ変更）
set -g @cts_color_accent '#D97757'  # 色（下の表を参照）
set -g @cts_color_active colour235  # 今いるウィンドウの行の背景
set -g @cts_context_windows 'claude-opus-5-5=1000000'  # モデルごとの context window のサイズ
```

tmux が既に割り当てているキー（例: `C-b` は `send-prefix`）を指定すると、プラグイン側の割り当てで上書きされます。

`@cts_preview popup` にすると一覧の下には出さず、キーを押したときに選択行のペインの画面を色つきで tmux のポップアップに出します。キーは下端のヘルプにも出ます。一覧のポップアップ（`prefix + B`）の中ではポップアップを重ねて開けないので、`popup` でも一覧の下に出します。`@cts_preview off` にすると今までどおりの表示に戻ります。`@cts_preview_key` に一覧のキー（`j` `k` `g` `G` `n` `p` `l` `q` `r`）を指定すると無視して `Space` を使います。`Ctrl` や `Alt` と一緒に押しても開きません。これらの設定はサイドバーを開いたときに読みます。

`@cts_label window` にすると、各行にはディレクトリとブランチの代わりに tmux のウィンドウを `番号:名前` で出します。ウィンドウ名を変えれば、次の更新で新しい名前になります。tmux の外で動いているセッションはディレクトリのままです。

既定（`@cts_label auto`）では、一覧はセッション、ウィンドウ、Claude の行の階層になり、各行は親の 1 段下にディレクトリとブランチを出します。複数のウィンドウがあるセッションでは、各ウィンドウが見出しになります。自分で名前を付けたウィンドウは `番号:名前`、それ以外は `番号` だけです。tmux はウィンドウに実行中のコマンドの名前を付けるので、Claude Code のウィンドウはバージョン番号になるためです。`automatic-rename` が off のウィンドウを、名前を付けたものとして扱います。`rename-window` や `new-window -n` で名前を付けると off になります。以前の平らな一覧に戻すには `@cts_label dir` にしてください。複数ウィンドウのセッションでは、各行にウィンドウ番号が付きます。

ウィンドウが 1 つだけのセッションでは、ウィンドウの見出しを出さず、行をセッションの下に置きます。ウィンドウに名前を付けていれば、セッションの見出しは `セッション/名前` になります。`@cts_single_window lines` にすると、名前付きのウィンドウには別の行の見出しを付けます。

`@cts_all_windows on` にすると、tmux のウィンドウをすべて tmux と同じ順に並べます。Claude のいないウィンドウは `番号:名前` の薄い行になり、`Enter` かクリックでそのウィンドウへ移動します。カーソルはこの行にも止まりますが、`n` / `p` と `prefix + C-n` / `prefix + C-p` では飛ばします。どれかのペインで Claude が動いているウィンドウは、Claude の行だけを出します。`link-window` で複数のセッションに入っているウィンドウは、そのうち tmux の順で最後のセッションの下に 1 回だけ出します。Claude の行も同じ扱いです。この設定はサイドバーを開くときに読みます。

色は役割ごとに別の設定で、tmux の色の書き方のうち次のものを使えます。色名（`black` `red` `green` `yellow` `blue` `magenta` `cyan` `white` と、`brightred` のような `bright` 付き、`default`）、`colour0`〜`colour255`（`color0`〜`color255` も可）、`#rrggbb` のどれかです。未設定や読めない値なら既定の色のままです。`coral` や `grey50` のような tmux の他の色名も読めないので、`#rrggbb` で書いてください。サイドバーは開くときに読むので、変えたら開き直してください。

| 設定 | 色を付ける箇所 | 既定値 |
|---|---|---|
| `@cts_color_accent` | タイトルと、今いるウィンドウのカーソル行にある名前（ウィンドウ番号があればその番号） | `magenta` |
| `@cts_color_cursor` | カーソル行の背景。この行では補足の文字を既定の文字色、薄い文字を補足の色で描く | `colour237` |
| `@cts_color_active` | 今いるウィンドウの行の背景 | `colour235` |
| `@cts_color_muted` | 補足の文字（ブランチ、2 行目のペインタイトルかプロンプト、ウィンドウの見出し、ヘルプの説明） | `colour245` |
| `@cts_color_dim` | 薄い文字（区切り線、待機の印） | `brightblack` |
| `@cts_color_waiting` | 承認待ちの印（`cts status --color` でも使う） | `yellow` |
| `@cts_color_running` | 稼働中の印（`cts status --color` でも使う） | `green` |
| `@cts_color_done` | 完了の印（`cts status --color` でも使う） | `cyan` |
| `@cts_color_warning` | context window の使用率（50% から） | `yellow` |
| `@cts_color_critical` | context window の使用率（80% から） | `red` |

`@cts_context_windows` には `モデル=トークン数` の組を空白区切りで書きます。モデルは Claude Code が transcript に書く ID（`claude-opus-5-5` など）です。設定しないとき、または設定にないモデルは、[Claude Code の公式のルール](https://code.claude.com/docs/en/model-config#extended-context)でサイズを判定します。Fable、Mythos、Opus 4.7 以降、Sonnet 5 以降、Haiku 5.5 以降のモデル、名前が `[1m]` で終わるモデル、200k トークンを超えて使っているときは 1M、それ以外は 200k です。`CLAUDE_CODE_DISABLE_1M_CONTEXT=1` を使っているときなど、この判定が外れる場合だけモデルを書いてください。モデルのサイズは、`claude -p --model <モデル> --output-format json "hi"` を実行して `modelUsage.<モデル ID>.contextWindow` を見れば分かります。

サイズは Claude Code に教えてもらうこともできます。[status line](https://code.claude.com/docs/en/statusline) の入力にはセッションごとの実際のサイズが入っていて、これは `@cts_context_windows` と上の判定より優先されます。任意の設定で、判定が外れるときだけ役に立ちます。status line のスクリプトで入力を読んだあとに 1 行足して、Claude を起動し直してください。

```bash
input=$(cat)
echo "$input" | ~/.tmux/plugins/claude-tmux-sidebar/bin/cts statusline
```

このコマンドは何も出力しないので、status line の表示は変わりません。

### 行の部品

Claude の行は 2 行で、それぞれの行に左と右の場所があります。`@cts_line1_left` `@cts_line1_right` `@cts_line2_left` `@cts_line2_right` に、その場所に並べる部品を空白で区切って書きます。既定は次のとおりです。

```tmux
set -g @cts_line1_left 'icon name branch'
set -g @cts_line1_right 'tool age'
set -g @cts_line2_left 'corner detail'
set -g @cts_line2_right 'context'
```

| 部品 | 出すもの |
|---|---|
| `icon` | 状態の印。稼働中は回る |
| `name` | ディレクトリ。`@cts_label window` ではウィンドウの `番号:名前` |
| `branch` | git のブランチ（`@cts_label window` では出ない） |
| `tool` | 稼働中と承認待ちのときに使っているツール |
| `age` | 今の状態になってからの時間 |
| `corner` | `└` |
| `detail` | 承認待ちなら何を求めているか、それ以外はペインのタイトル、無ければ最後のプロンプト |
| `title` | ペインのタイトルだけ。Claude Code が先頭に付ける印は除く。タイトルが無ければ空 |
| `context` | context window の使用率。50% と 80% から色が変わる |

`@` で始まる語は自分で作る部品です。別のオプションの名前（`@` の後は英数字と `_` `-`）を書き、そのオプションの値に tmux の format を書きます。値は更新のたびに Claude のペインごとに展開されます。場所を空にするには `none` だけを書きます。tmux は空の値と未設定を区別できないので、空の値は未設定として扱います。知らない語、使えない `@` の名前、他の語と一緒に書いた `none` を含む場所は、既定のままになります。部品の間は空白 1 つで、中身が空の部品は間の空白ごと消えます。`@cts_cmd_` で始まる語は、[コマンド部品](#コマンド部品)になります。

`@cts_line2_left` と `@cts_line2_right` をどちらも `none` にすると、各セッションは 1 行になります。どちらかに部品があれば、中身が空でも 2 行目は残ります。

たとえば、別のツールが `tmux set -p -t "$TMUX_PANE" @my_tag api` で Claude のペインに付けたタグを、ツールの前にバッジとして出すには次のように書きます。

```tmux
set -g @my_badge '#{?@my_tag,#[fg=black bg=cyan] #{@my_tag} ,}'
set -g @cts_line1_right '@my_badge tool age'
```

部品の値の中の `#[...]` は、tmux の status line と同じく、その部品の終わりまでスタイルを変えます。使えるのは `fg=` と `bg=`（色は `@cts_color_*` と同じ書き方で、`default` は行の色）、`bold` `dim` `italics` `underscore` `reverse` `strikethrough` `blink` `hidden` とその頭に `no` を付けたもの、`none`、`default` です。語はカンマか空白で区切り、それ以外の語は無視します。`##` は `#` の文字になります。status line と同じく、format が差し込んだ値（ペインのタイトルやペインのオプション）の中の `#[...]` もスタイルとして効きます（`hidden` や、同じ `fg` と `bg` で文字が見えなくなることがあります）。指定した背景は、カーソル行と今いるウィンドウの行でもそのまま残ります。制御文字と見えない文字は取り除きます。`#()` はコマンドを実行せず空になります。コマンドの出力を出すには[コマンド部品](#コマンド部品)を使います。tmux の外のセッションにはペインが無いので、`@` の部品は空になります。

tmux は `@名前` をペイン、ウィンドウ、セッション、グローバルの順に探します。そのため、部品と同じ名前のオプションがペインにあると、そのペインでは部品の format の代わりにそれが展開されます。部品には、読み取るペインのオプションと別の名前を付けてください（上の例の `@my_badge` と `@my_tag`）。部品の format が `#{E:…}` で自分自身を展開すると、直接でも他のオプションを経由しても tmux のサーバーが止まります。部品の中で `E:` を使うときは気をつけてください。

幅が足りないときは、右の場所を先に収めます。1 行目では左に少なくとも 12 セル、2 行目では 1 セルを残し、左の場所は残りの幅を使います。場所の中では先頭の部品から残し、末尾を `…` で切ります。ただし `branch` は 4 セル取れないときは切らずに外し、`icon` `corner` `context` は切りません。

4 つの `@cts_line*` はサイドバーを開くときに読むので、変えたら開き直してください。自分で作った部品の値と、そこから読むペインのオプションは、更新のたびに展開し直します。

### 状態のペインオプション

tmux の中の Claude のペインには 3 つのペインオプションが付きます。自分で作る部品、`window-status-format`、`display -p` など、tmux の format ならどこからでも読めます。

| オプション | 値 |
|---|---|
| `@cts_status` | `waiting` `running` `done` `idle` のどれか。状態の印と同じ（サブエージェントが承認を待っていればセッションは `waiting`） |
| `@cts_tool` | 稼働中と承認待ちのとき、`tool` 部品と同じツール。`Bash`、`mcp__github__create_pull_request`、`Question`、`Agent` など。英数字と `_` `.` `:` `-` 以外の文字は除き、64 文字までにする。それ以外の状態では未設定 |
| `@cts_session_id` | Claude Code のセッション ID |

たとえば、承認待ちのセッションにだけバッジを出すには次のように書きます。

```tmux
set -g @my_badge '#{?#{==:#{@cts_status},waiting},#[fg=black bg=yellow] wait ,}'
set -g @cts_line1_right '@my_badge tool age'
```

値が無いときは空文字ではなく未設定になります。オプションはセッションが始まったときと、状態かツールが変わったときに hook が書くので、サイドバーを閉じていても正しい値が残ります。セッションが終わると hook が消します。ただし、そのペインで新しいセッションがすでに書いていれば消しません。サイドバーを開いていれば、hook が書けなかった値（古い版の hook、tmux が応答しなかったとき）はサイドバーが書きます。SessionEnd の hook が呼ばれないまま終わったセッション（落ちたものなど）の値も、サイドバーが消します。tmux の外のセッションにはペインオプションがありません。

`@cts_` で始まるオプションは claude-tmux-sidebar が使います。自分の部品やオプションの名前には使わないでください。

### コマンド部品

コマンドの出力をセッションごとに部品として出せます。`@cts_cmd_<名前>` というオプションにコマンドを書き、その名前を場所に書きます。実行の間隔（秒）は `@cts_cmd_<名前>_interval` に書きます。たとえば、`~/.tags.tsv`（1 行にセッション ID、タブ、タグ）がセッションに付けたタグをバッジとして出し、タグの無いセッションには何も出さないようにするには、次のように書きます。

```tmux
set -g @cts_cmd_tag 'awk -F"\t" -v id="$CTS_SESSION_ID" "\$1==id{t=\$2} END{if(t!=\"\")print \"#[fg=black bg=cyan] \" t \" \"}" ~/.tags.tsv'
set -g @cts_cmd_tag_interval 5
set -g @cts_line1_right '@cts_cmd_tag tool age'
```

`<名前>` は英数字と `_` `-` で、`_interval` で終わる名前は使えません。`@cts_cmd_shell` は部品ではありません（後述）。使えない名前を含む場所は、既定のままになります。

コマンドは一覧にある Claude のセッション（この tmux サーバーのセッションと tmux の外のセッション。スクロールで見えない行も含む）ごとに、一覧の描画を止めずに実行します。同時に実行するのは 1 つの一覧につき 4 本までで、ほかのコマンドはその間待ちます。前回の実行が終わってから間隔（整数の秒）が過ぎると実行し直します（未設定か整数でなければ 10 秒、1 秒より短くはなりません）。セッションの状態が変わったときも、1 秒に 1 回までで実行し直します。ツールが変わっただけでは実行しません。コマンドを実行するのは画面に出ている一覧だけで、ポップアップと、アタッチしている tmux セッションの今のウィンドウにあるサイドバーです。出力は共有するので、サイドバーとポップアップをいくつ開いていても、コマンドはセッションごとに 1 回だけ実行します。

シェルには `printf '\036'; ` に続けてコマンドをそのまま渡すので、出力はまず目印の文字 `\036`（record separator）を出します。最後の目印より後の出力は先頭の 4 KiB だけを残し、その中で文字のある最後の行を出します。それより長く出力しても、コマンドは最後まで読んで終わらせます。シェルの起動ファイルが出力したものは目印より前に来るので、部品には出ません。コマンドが何も出力しなければ、部品は空です。コマンドに届く前にシェルが失敗すると目印が出ないので、部品は空になります。コマンド自身が `\036` を出力したときは、その最後のものより後だけを使います。自分で作る部品と同じく `#[...]` はスタイルになるので、よそから来た文字列を出力するコマンドは、行の文字のスタイルを変えたり隠したりできます。制御文字は取り除きます。エラー出力（stderr）は出しません。

失敗した（0 以外の終了コードで終わった）コマンドと、3 秒たっても終わらないコマンドの部品は空になります。3 秒を過ぎたコマンドは止めます。コマンドはそれぞれ専用のプロセスグループで実行し、コマンドが終わるか止められると、そのグループに残ったもの（`&` でバックグラウンドに起動したプロセスなど）も止めます。実行し直している間は、前の出力を出し続けます。最初の実行が終わるまでの部品と、オプションが未設定か空の部品は空です。

セッションの情報は環境変数で渡し、コマンドの文字列には埋め込みません。

| 変数 | 値 |
|---|---|
| `CTS_SESSION_ID` | Claude Code のセッション ID |
| `CTS_STATUS` | `waiting` `running` `done` `idle` のどれか。`@cts_status` と同じ |
| `CTS_TOOL` | `@cts_tool` と同じツール。無ければ空 |
| `CTS_CWD` | セッションの作業ディレクトリ |
| `CTS_PANE` | セッションの tmux ペイン（`%12` など）。tmux の外のセッションでは空 |
| `CTS_TRANSCRIPT` | セッションの transcript のパス |

コマンドはホームディレクトリで実行します。コマンドの中の `git` が、想定していないリポジトリの設定で動くのを避けるためです。セッションのディレクトリで実行するには、先頭に `cd "$CTS_CWD" &&` を書きます。コマンドは端末なしで実行し、`TMUX_PANE`（セッションではなくサイドバーのペインを指す）は渡しません。`TMUX` は残すので、`tmux display -p -t "$CTS_PANE" …` は使えます。

`@cts_cmd_shell` で、コマンドを実行するものを選べます。値を空白で区切った語（シェルとしては解釈せず、`~` も展開しません）をコマンドの前に置き、コマンドは最後の引数になります。未設定か空なら `/bin/sh -c` です。

| `@cts_cmd_shell` | この値のときのコマンド |
|---|---|
| `bash -c` | bash の構文で書ける。起動ファイルは読まない |
| `bash -ic` | 毎回読む `~/.bashrc` の関数と alias を呼べる。`set -g @cts_cmd_ci 'my_ci_func'` |
| `zsh -c` | zsh の構文で書け、`-i` なしでも読む `~/.zshenv` の関数を呼べる |
| `zsh -ic` | 毎回読む `~/.zshrc` の関数も呼べる |

シェルは、コマンドの前に置く `printf '\036'; ` を実行できる必要があります。`sh` `dash` `bash` `zsh` は実行できます。`-i` で起動したシェルは、実行のたびに起動ファイルを読み、その時間も 3 秒に含まれます。`~/.bashrc` や `~/.zshrc` が重いときは、間隔を長くするか、コマンドが使う関数を別のファイルに分けてそれだけを読みます。既定のシェルで `bash -c '. ~/.bash_funcs; my_ci_func'` のようなコマンドを書くか、`zsh -c` なら関数を `~/.zshenv` に置きます。

サイドバーは、コマンドと間隔と `@cts_cmd_shell` を、`@cts_line*` と同じく開くときに読みます。

## status line と通知

サイドバーを閉じていても、別のウィンドウにいても、手が必要なセッションに気づけます。`cts status` は承認待ち・稼働中・完了の Claude の数を `◆2 ⠹1 ✓3` のように出します。0 件の状態は出さず、どれも 0 なら何も出しません。稼働中の印はサイドバーのスピナーと同じく 1 秒に 1 コマ回ります。tmux がこのコマンドを実行し直すのは `status-interval` 秒ごとなので、回して見たいなら 1 にしてください。既定の 15 秒ではほとんど止まって見えます。`status-right` に書いて使います。

```tmux
set -g status-right '#(~/.tmux/plugins/claude-tmux-sidebar/bin/cts status) %H:%M'
set -g status-interval 1   # tmux が実行し直す間隔（秒、既定は 15）
```

色を付けるなら tmux のスタイルで囲むか、`--color` を付けます。`--color` では件数ごとに `@cts_color_waiting`・`@cts_color_running`・`@cts_color_done` の色が付きます（既定は黄・緑・シアン）。色を付けた件数の後ろには `#[fg=default]` が入ります。書ける色はサイドバーと同じで、読めない値なら既定の色になります。

```tmux
set -g status-right '#[fg=yellow]#(~/.tmux/plugins/claude-tmux-sidebar/bin/cts status)#[default] %H:%M'
set -g status-right '#(~/.tmux/plugins/claude-tmux-sidebar/bin/cts status --color) %H:%M'
```

`@cts_notify` を設定すると、セッションが承認待ちや完了になったときに知らせます。

| 値 | 通知 |
|---|---|
| `off`（既定） | なし |
| `tmux` | 使っているクライアントに `◆ api:2 承認待ち` のように表示し（tmux セッション名、ウィンドウが複数あればその番号、状態）、そのセッションのウィンドウでベルを鳴らす |
| `os` | デスクトップ通知。macOS は `osascript`、Linux は `notify-send` を使い、コマンドが無ければ何もしない |
| `all` | 両方 |

最後に使ったクライアントにそのセッションのウィンドウが映っているときは知らせません。ただし、そのウィンドウで別のペインをズームしているときは知らせます。もともと同じ状態だったセッションも知らせません。Claude Code の承認の通知はプロンプトが出てから 6 秒ほどで届くので、答えたあとに届くことがあります。直前の hook から 5 秒以内に届いたものでは知らせません。通知するのは tmux の中で動いているセッションだけです。

hook は設定を tmux に問い合わせずに済むよう、プラグインが tmux の読み込み時に書く `~/.cache/claude-tmux-sidebar/notify` から読みます。`off` のとき hook が tmux を呼ぶのは、[状態のペインオプション](#状態のペインオプション)を書くときだけです。tmux の中のセッションが始まったときと、状態かツールが変わったときに 1 回呼び、0.3 秒で応答が無ければあきらめます。`@cts_notify` を変えたら `tmux source ~/.tmux.conf` で設定を読み込み直してください。

## 必要なもの

- tmux 3.2+
- Claude Code
- macOS または Linux（arm64 / x86_64）。ビルド済みバイナリのダウンロードと検証に `curl` と `ssh-keygen`（OpenSSH 8.1 以降）、または自前でビルドするなら [Rust ツールチェーン](https://rustup.rs)
- `jq`（`install.sh` を使う場合のみ）

初回の起動時に、対応する GitHub Release から自分の環境向けのバイナリをダウンロードし、SHA-256 と SSH 署名（[`scripts/allowed_signers`](scripts/allowed_signers) の公開鍵に対する `ssh-keygen -Y verify`。リリースのワークフローがこの鍵で署名します）を検証します。どちらかに通らないバイナリは採用せず、ビルドにも切り替えずにエラーで止まります。`cargo` でビルドするのは、Release にお使いの環境向けのバイナリが無いときだけです。リリースのバイナリには、あわせて [build provenance attestation](https://docs.github.com/ja/actions/security-for-github-actions/using-artifact-attestations) が付いていて、次で確認できます:

```sh
gh attestation verify ~/.tmux/plugins/claude-tmux-sidebar/bin/claude-tmux-sidebar --repo torikatsupg/claude-tmux-sidebar
```

## インストール

サイドバーを描く **tmux プラグイン** と、各セッションの状態を書き出す **Claude Code の hook** の 2 つを入れます。[クイックスタート](#クイックスタート) で両方入ります。それ以外の入れ方:

- **リリースではなく `main` を追う**: `set -g @plugin 'torikatsupg/claude-tmux-sidebar'`。タグでの固定をおすすめします。タグを書き換えるまで何も変わらず、リリースのタグは移動も削除もできません。
- **Claude Code プラグインをリリースに固定する**: `/plugin marketplace add torikatsupg/claude-tmux-sidebar#v0.15.0` のあと `/plugin install tmux-sidebar@torikatsupg`。タグを付けずに同じ 2 行を実行すれば、`--marketplace` の無い古い Claude Code でも入ります。
- **Claude Code プラグインを使わずに hook を入れる**: `~/.tmux/plugins/claude-tmux-sidebar/install.sh --hooks-only` で `~/.claude/settings.json` に登録します（実行前にバックアップ `settings.json.bak.<日時>` を作成）。プラグインと両方入れると hook が 2 回ずつ走るので、どちらか一方にしてください。
- **TPM を使わない**:

  ```sh
  git clone --branch v0.15.0 https://github.com/torikatsupg/claude-tmux-sidebar ~/.tmux/plugins/claude-tmux-sidebar
  ~/.tmux/plugins/claude-tmux-sidebar/install.sh
  ```

  hook を登録し、`~/.tmux.conf` に `run-shell '.../sidebar.tmux'` を追記します（tmux の中で実行した場合はその場で読み込みます）。

起動済みの Claude Code は再起動すると hook が有効になります。

### アンインストール

- TPM: `@plugin` 行を消して `prefix + alt + u`
- Claude Code プラグイン: `/plugin uninstall tmux-sidebar@torikatsupg`
- `install.sh`: `./install.sh --uninstall`

## プライバシー

データは手元のマシンから出ません。各 Claude セッションの状態は `~/.cache/claude-tmux-sidebar/<session_id>.json` に本人だけが読める権限で保存され、セッションが終わると消えます。中身はセッション ID・作業ディレクトリ・ツール名・tmux ペイン・Claude のプロセス ID・セッションの transcript のパス・最後のプロンプトの先頭 200 文字です。動いているサブエージェント（説明）も保存します。セッション ID・状態・ツール名は、そのセッションの tmux ペインのオプションにも入るので、tmux サーバーに接続できるプログラムなら読めます。[コマンド部品](#コマンド部品)は、各コマンドがセッションごとに最後に出力した行を `~/.cache/claude-tmux-sidebar/parts/` に本人だけが読める権限で保存し、セッションとともに消します。git ブランチと context の使用率、プレビューに出す Claude の最後の返答とセッション recap、承認待ちのツールは、サイドバーがその transcript の末尾から読み取り、保存はしません。ブランチと変更の要約は、選んだセッションやウィンドウのディレクトリで `git rev-parse --abbrev-ref HEAD` と `git diff --shortstat HEAD` を実行して得ます。ほかのセッションと同じリポジトリかを見るため、それぞれのディレクトリで `git rev-parse --show-toplevel` も実行します。

デバッグ用に `CTS_DEBUG=1` を付けて Claude を起動すると、hook の生 payload が `~/.cache/claude-tmux-sidebar/debug.log` に残ります。**このログにはプロンプトやツールの入力がそのまま入る**ので、使い終わったら消し、共有する前に中身を確認してください。

## 制約

- Esc で中断したターンや、承認を拒否して止まったターンは、60 秒後に「待機」に戻るまで「稼働中」か「承認待ち」のままです。
- zoom 中のウィンドウにはサイドバーを足しません（zoom が解除されてしまうため）。次に訪れたときに足します。

## 開発に参加する

仕組み・開発環境・リリース手順は [CONTRIBUTING.md](CONTRIBUTING.md)（英語）にまとめています。

## ライセンス

[MIT](LICENSE)
