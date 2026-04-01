# mlbt Fantasy Fork

`mlbt` is a terminal UI for MLB data. This fork keeps the original scoreboard, gameday, stats, standings, team pages, and player pages, and adds a fantasy-focused dashboard on top.

It is built for a simple workflow:

- open the app in your terminal
- check your roster and tracked teams
- scan trends, alerts, and matchup notes
- make faster fantasy lineup decisions

## What This Fork Adds

Compared with upstream `mlb-rs/mlbt`, this fork adds a new `Fantasy` tab with:

- fantasy watchlist from config
- tracked teams overview
- `all` / `active today` filtering
- `all roles` / `hitters` / `pitchers` filtering
- 7 / 15 / 30 day trend summaries
- start/sit hints
- matchup hints
- in-app fantasy alerts
- closer / save-chance style bullpen heuristics

## Core Features

The app now has five main tabs:

- `Scoreboard`: daily schedule, scores, box score, probable pitchers, win probability
- `Gameday`: pitch-by-pitch game view, strike zone, at-bat navigation, hit quality, leverage
- `Stats`: hitting and pitching stats for players or teams, sorting, fuzzy search, date ranges
- `Standings`: division and league standings, team page entry point
- `Fantasy`: your tracked roster, tracked teams, trends, alerts, start/sit context

## Installation

### 1. Install Rust

If `cargo` is not installed yet:

```bash
curl https://sh.rustup.rs -sSf | sh
source "$HOME/.cargo/env"
```

Verify it:

```bash
cargo --version
rustc --version
```

### 2. Run This Project

From the project directory:

```bash
cd /Users/caita/mlb
source "$HOME/.cargo/env"
cargo run
```

If you want a compiled binary first:

```bash
cd /Users/caita/mlb
source "$HOME/.cargo/env"
cargo build
./target/debug/mlbt
```

## Everyday Usage

Open the app:

```bash
cargo run
```

Then use:

- `1` for `Scoreboard`
- `2` for `Gameday`
- `3` for `Stats`
- `4` for `Standings`
- `5` for `Fantasy`
- `q` to quit
- `?` to open help

## Fantasy Tab

Press `5` to open the fantasy dashboard.

The current fantasy view includes:

- tracked team cards for today's games
- watchlist table for your roster
- player detail panel
- trend summaries
- alerts panel
- start/sit hints
- matchup hints

### Fantasy Keybindings

| Key | Action |
|---|---|
| `5` | open Fantasy tab |
| `j` / `↓` | move down in watchlist |
| `k` / `↑` | move up in watchlist |
| `Tab` / `→` | next fantasy section |
| `←` | previous fantasy section |
| `f` | toggle `all` / `active today` |
| `r` | toggle `all roles` / `hitters` / `pitchers` |

### Fantasy Alerts

The fantasy tab can surface in-app alerts such as:

- lineup-related context
- scoring plays
- home runs
- stolen bases
- pitching changes
- closer-watch style leverage spots
- save-chance openings

These alerts update while the app is open and receiving fresh game data.

## Other Tabs

### Scoreboard

Press `1`.

| Key | Action |
|---|---|
| `j` / `↓` | move down |
| `k` / `↑` | move up |
| `Enter` | open selected game in Gameday |
| `:` | open date picker |
| `w` | toggle win probability |
| `h` | view home team box score |
| `a` | view away team box score |
| `Shift + j` / `↓` | scroll box score down |
| `Shift + k` / `↑` | scroll box score up |

### Gameday

Press `2`.

| Key | Action |
|---|---|
| `i` | toggle info pane |
| `p` | toggle pitches pane |
| `b` | toggle box score pane |
| `w` | toggle win probability |
| `j` / `↓` | previous at bat |
| `k` / `↑` | next at bat |
| `l` | jump to live at bat |
| `s` | jump to first at bat |
| `h` | view home team box score |
| `a` | view away team box score |
| `Shift + j` / `↓` | scroll box score down |
| `Shift + k` / `↑` | scroll box score up |

### Stats

Press `3`.

| Key | Action |
|---|---|
| `h` | hitting stats |
| `p` | pitching stats |
| `t` | team stats |
| `l` | player stats |
| `←` / `→` / `Tab` | switch pane |
| `j` / `↓` | move down |
| `k` / `↑` | move up |
| `Shift + j` / `↓` | page down |
| `Shift + k` / `↑` | page up |
| `Enter` | open selected player or team |
| `:` | open date picker |
| `Ctrl + f` | fuzzy search |
| `o` | toggle options pane |
| `s` | sort by selected stat |

### Standings

Press `4`.

| Key | Action |
|---|---|
| `j` / `↓` | move down |
| `k` / `↑` | move up |
| `Enter` | open team page |
| `:` | open date picker |
| `l` | toggle division / league view |

### Team Page

Open from `Stats` or `Standings` with `Enter`.

| Key | Action |
|---|---|
| `←` / `→` / `Tab` | switch section |
| `j` / `↓` | move down |
| `k` / `↑` | move up |
| `Shift + j` / `↓` | page down |
| `Shift + k` / `↑` | page up |
| `c` | toggle calendar |
| `r` | toggle roster type |
| `Enter` | open player profile |
| `Esc` | close team page |

### Player Profile

Open from `Stats` or a team roster with `Enter`.

| Key | Action |
|---|---|
| `s` | toggle stat category |
| `j` / `↓` | scroll down |
| `k` / `↑` | scroll up |
| `Shift + j` / `↓` | page down |
| `Shift + k` / `↑` | page up |
| `Esc` | close profile |

### Date Picker

Use `:` from tabs that support date navigation.

| Key | Action |
|---|---|
| `←` / `→` | move date |
| `Enter` | confirm date |
| `Esc` | cancel |
| `t` or `today` | return to today |

## Config

The app reads `mlbt.toml` from the standard config directory:

- Linux: `/home/<user>/.config/mlbt/mlbt.toml`
- macOS: `/Users/<user>/Library/Application Support/mlbt/mlbt.toml`
- Windows: `C:\Users\<user>\AppData\Roaming\mlbt\mlbt.toml`

On your machine, that is:

- `/Users/caita/Library/Application Support/mlbt/mlbt.toml`

### Supported Settings

- `favorite_team`
- `timezone`
- `log_level`
- `tracked_players`
- `tracked_teams`
- `alert_preferences`

### Example Config

```toml
# Optional upstream settings
favorite_team = "Chicago Cubs"
timezone = "America/Los_Angeles"
log_level = "error"

[[tracked_players]]
name = "Ronald Acuna Jr."
team = "Atlanta Braves"
role = "OF"
notes = "Fantasy starter"

[[tracked_players]]
name = "Yoshinobu Yamamoto"
team = "Los Angeles Dodgers"
role = "SP"
notes = "Watch ratios and strikeouts"

[[tracked_teams]]
name = "Los Angeles Dodgers"
priority = 1

[[tracked_teams]]
name = "Atlanta Braves"
priority = 2

[alert_preferences]
lineups = true
scoring_plays = true
closer_changes = true
player_milestones = true
```

### Editing Your Roster

Add or remove entries under:

- `[[tracked_players]]` for players
- `[[tracked_teams]]` for teams

Then restart the app:

```bash
cargo run
```

## Does It Update Automatically?

Yes, while the app is open.

- On startup it fetches fresh MLB data
- While running, the existing refresh loop keeps schedule and live game data moving
- The Fantasy tab uses that same live and schedule data for alerts and today context

It does not currently run as a background service when the app is closed.

## Verification

This fork has been verified locally with:

```bash
cargo test
```

Current result:

- `31 passed; 0 failed`

## License

This project remains under the [MIT License](LICENSE).

## Copyright Notice

The data used in this application is supplied by MLB's Stats API. Use of that data is subject to MLB's terms and copyright notice:

http://gdx.mlb.com/components/copyright.txt

This application and its author are not affiliated with MLB.
