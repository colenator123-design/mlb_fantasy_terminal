use crate::config::{AlertPreferencesConfig, TrackedPlayerConfig, TrackedTeamConfig};
use crate::state::app_settings::AppSettings;
use chrono::DateTime;
use mlbt_api::client::StatGroup;
use mlbt_api::live::LiveResponse;
use mlbt_api::plays::Play;
use mlbt_api::schedule::{Game, ScheduleResponse};
use mlbt_api::stats::{StatSplit, StatsResponse};
use std::collections::HashMap;
use tui::widgets::TableState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FantasySection {
    #[default]
    Home,
    Watchlist,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FantasyFilter {
    #[default]
    All,
    ActiveToday,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FantasyRoleFilter {
    #[default]
    All,
    Hitters,
    Pitchers,
}

#[derive(Clone, Debug)]
pub struct FantasyWatchRow {
    pub name: String,
    pub team: String,
    pub role: String,
    pub today: String,
    pub status: String,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct FantasyTeamCard {
    pub team: String,
    pub matchup: String,
    pub status: String,
    pub first_pitch: String,
    pub probable_pitcher: String,
}

#[derive(Clone, Debug)]
pub struct FantasyAlert {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, Default)]
pub struct FantasyTrendSummary {
    pub by_window: HashMap<u8, String>,
}

#[derive(Default)]
pub struct FantasyState {
    pub section: FantasySection,
    pub filter: FantasyFilter,
    pub role_filter: FantasyRoleFilter,
    pub watchlist_state: TableState,
    pub watchlist: Vec<FantasyWatchRow>,
    pub tracked_teams: Vec<TrackedTeamConfig>,
    pub team_cards: Vec<FantasyTeamCard>,
    pub alerts: Vec<FantasyAlert>,
    pub trends: HashMap<String, FantasyTrendSummary>,
    pub alert_preferences: AlertPreferencesConfig,
    pub last_live_game_id: Option<u64>,
    pub last_live_at_bat: Option<u8>,
}

impl FantasyState {
    pub fn apply_settings(&mut self, settings: &AppSettings) {
        self.tracked_teams = settings.tracked_teams.clone();
        self.alert_preferences = settings.alert_preferences.clone();
        self.watchlist = settings
            .tracked_players
            .iter()
            .map(|player| Self::tracked_player_to_row(player, None, settings))
            .collect();

        if self.watchlist.is_empty() {
            self.watchlist = Self::sample_watchlist();
        }
        self.sort_watchlist();

        if self.tracked_teams.is_empty() {
            self.team_cards = Self::sample_team_cards();
        }
        self.alerts = Self::sample_alerts();

        self.ensure_valid_selection();
    }

    pub fn update_schedule(&mut self, settings: &AppSettings, schedule: &ScheduleResponse) {
        self.team_cards = self.build_team_cards(settings, schedule);

        if !settings.tracked_players.is_empty() {
            self.watchlist = settings
                .tracked_players
                .iter()
                .map(|player| {
                    let game = Self::find_game(schedule, player.team.as_deref());
                    Self::tracked_player_to_row(player, game, settings)
                })
                .collect();
        }

        if self.watchlist.is_empty() {
            self.watchlist = Self::sample_watchlist();
        }
        self.sort_watchlist();

        self.alerts = self.build_alerts(settings, schedule);
        self.ensure_valid_selection();
    }

    pub fn update_live_data(&mut self, settings: &AppSettings, live_data: &LiveResponse) {
        if self.last_live_game_id != Some(live_data.game_pk) {
            self.last_live_game_id = Some(live_data.game_pk);
            self.last_live_at_bat = None;
        }

        let Some(play) = live_data.live_data.plays.current_play.as_ref() else {
            return;
        };

        let at_bat = play.about.at_bat_index;
        if self.last_live_at_bat == Some(at_bat) {
            return;
        }
        self.last_live_at_bat = Some(at_bat);

        if let Some(alert) = self.build_live_alert(settings, play, live_data) {
            self.alerts.insert(0, alert);
            self.alerts.truncate(6);
        }
    }

    pub fn update_trends(
        &mut self,
        settings: &AppSettings,
        stats: &StatsResponse,
        group: StatGroup,
        window_days: u8,
    ) {
        let tracked = settings
            .tracked_players
            .iter()
            .map(|player| {
                (
                    Self::normalize_team_name(&player.name),
                    player.team.as_deref().map(Self::normalize_team_name),
                )
            })
            .collect::<Vec<_>>();

        for stat in &stats.stats {
            for split in &stat.splits {
                let Some(player) = &split.player else {
                    continue;
                };
                let normalized_name = Self::normalize_team_name(&player.full_name);
                let normalized_team = split
                    .team
                    .as_ref()
                    .map(|team| Self::normalize_team_name(&team.name));

                let is_tracked = tracked.iter().any(|(name, team)| {
                    name == &normalized_name
                        && (team.is_none() || *team == normalized_team)
                });
                if !is_tracked {
                    continue;
                }

                let summary = match (&split.stat, group) {
                    (StatSplit::Hitting(h), StatGroup::Hitting) => format!(
                        "{}d: {} HR | {} SB | {} RBI | {} OPS",
                        window_days, h.home_runs, h.stolen_bases, h.rbi, h.ops
                    ),
                    (StatSplit::Pitching(p), StatGroup::Pitching) => format!(
                        "{}d: {} IP | {} ERA | {} WHIP | {} K",
                        window_days, p.innings_pitched, p.era, p.whip, p.strike_outs
                    ),
                    _ => continue,
                };

                self.trends
                    .entry(normalized_name)
                    .or_default()
                    .by_window
                    .insert(window_days, summary);
            }
        }
    }

    pub fn next(&mut self) {
        let indices = self.filtered_indices();
        if indices.is_empty() {
            self.watchlist_state.select(None);
            return;
        }
        let current = self.watchlist_state.selected().unwrap_or(indices[0]);
        let position = indices.iter().position(|&idx| idx == current).unwrap_or(0);
        let next = if position + 1 < indices.len() {
            indices[position + 1]
        } else {
            indices[0]
        };
        self.watchlist_state.select(Some(next));
    }

    pub fn previous(&mut self) {
        let indices = self.filtered_indices();
        if indices.is_empty() {
            self.watchlist_state.select(None);
            return;
        }
        let current = self.watchlist_state.selected().unwrap_or(indices[0]);
        let position = indices.iter().position(|&idx| idx == current).unwrap_or(0);
        let previous = if position == 0 {
            *indices.last().unwrap_or(&indices[0])
        } else {
            indices[position - 1]
        };
        self.watchlist_state.select(Some(previous));
    }

    pub fn next_section(&mut self) {
        self.section = match self.section {
            FantasySection::Home => FantasySection::Watchlist,
            FantasySection::Watchlist => FantasySection::Home,
        };
    }

    pub fn previous_section(&mut self) {
        self.next_section();
    }

    pub fn toggle_filter(&mut self) {
        self.filter = match self.filter {
            FantasyFilter::All => FantasyFilter::ActiveToday,
            FantasyFilter::ActiveToday => FantasyFilter::All,
        };
        self.ensure_valid_selection();
    }

    pub fn toggle_role_filter(&mut self) {
        self.role_filter = match self.role_filter {
            FantasyRoleFilter::All => FantasyRoleFilter::Hitters,
            FantasyRoleFilter::Hitters => FantasyRoleFilter::Pitchers,
            FantasyRoleFilter::Pitchers => FantasyRoleFilter::All,
        };
        self.ensure_valid_selection();
    }

    pub fn selected_player(&self) -> Option<&FantasyWatchRow> {
        let idx = self.watchlist_state.selected()?;
        self.watchlist.get(idx)
    }

    pub fn filter_label(&self) -> &'static str {
        match self.filter {
            FantasyFilter::All => "all",
            FantasyFilter::ActiveToday => "active today",
        }
    }

    pub fn role_filter_label(&self) -> &'static str {
        match self.role_filter {
            FantasyRoleFilter::All => "all roles",
            FantasyRoleFilter::Hitters => "hitters",
            FantasyRoleFilter::Pitchers => "pitchers",
        }
    }

    pub fn filtered_watchlist(&self) -> Vec<(usize, &FantasyWatchRow)> {
        self.watchlist
            .iter()
            .enumerate()
            .filter(|(_, player)| self.matches_filter(player))
            .collect()
    }

    pub fn selected_player_trends(&self) -> Vec<String> {
        let Some(player) = self.selected_player() else {
            return vec!["No tracked player selected.".to_string()];
        };
        let key = Self::normalize_team_name(&player.name);
        let Some(summary) = self.trends.get(&key) else {
            return vec![
                "Trend data loading...".to_string(),
                "Once the range stats return, 7/15/30 day summaries will show here.".to_string(),
            ];
        };

        let mut windows = summary.by_window.iter().collect::<Vec<_>>();
        windows.sort_by_key(|(window, _)| **window);
        windows.into_iter().map(|(_, line)| line.clone()).collect()
    }

    pub fn selected_player_decision_hints(&self) -> Vec<String> {
        let Some(player) = self.selected_player() else {
            return vec!["No player selected.".to_string()];
        };

        let mut hints = Vec::new();
        let status = player.status.to_ascii_lowercase();
        let today = player.today.to_ascii_lowercase();
        let role = player.role.to_ascii_lowercase();
        let notes = player.notes.to_ascii_lowercase();
        let trend_lines = self.selected_player_trends();
        let trends = trend_lines.join(" ").to_ascii_lowercase();
        let parsed_hitter = Self::parse_hitter_trends(&trend_lines);
        let parsed_pitcher = Self::parse_pitcher_trends(&trend_lines);
        let is_pitcher = role.contains("sp")
            || role.contains("rp")
            || role.contains("pitch")
            || role.contains("starter")
            || role.contains("reliever");

        if status.contains("off day") || today.contains("no game") {
            hints.push("Sit: no game on the schedule today.".to_string());
        } else if status.contains("in progress") {
            hints.push("Live: already active today, track category accumulation.".to_string());
        } else if status.contains("scheduled") || status.contains("pre-game") {
            hints.push("Start: game is on the board today.".to_string());
        }

        if notes.contains("opposing sp: tbd") {
            hints.push("Watch: opposing starter is still TBD.".to_string());
        } else if notes.contains("opposing sp:") {
            hints.push("Matchup: opposing probable starter is known.".to_string());
        }

        if !is_pitcher {
            if let Some(hitter) = parsed_hitter.iter().find(|trend| trend.window_days == 7) {
                if hitter.ops >= 0.900 || hitter.hr >= 2 || hitter.sb >= 2 || hitter.rbi >= 5 {
                    hints.push("Start lean: recent hitter trend looks warm.".to_string());
                } else if hitter.ops < 0.650 && hitter.hr == 0 && hitter.sb == 0 {
                    hints.push("Sit lean: recent hitter production is cold.".to_string());
                }
            }
            hints.push("Hitting: confirm lineup spot before first pitch when possible.".to_string());
        } else {
            if let Some(pitcher) = parsed_pitcher.iter().find(|trend| trend.window_days == 7) {
                if pitcher.era <= 3.50
                    && pitcher.whip <= 1.20
                    && pitcher.strike_outs >= 8
                    && pitcher.ip != "0.0"
                {
                    hints.push("Start lean: recent pitcher ratios look usable.".to_string());
                } else if pitcher.era >= 5.00 || pitcher.whip >= 1.45 {
                    hints.push("Sit lean: recent pitcher ratios look risky.".to_string());
                }
            }
            hints.push("Pitching: check innings and ratio risk before locking.".to_string());
        }

        if !trends.contains("opposing sp:") && !status.contains("in progress") && !today.contains("no game")
        {
            hints.push("Watch: matchup context is still limited.".to_string());
        }

        if hints.is_empty() {
            hints.push("Watch: not enough context yet for a stronger signal.".to_string());
        }

        hints
    }

    pub fn selected_player_matchup_hints(&self) -> Vec<String> {
        let Some(player) = self.selected_player() else {
            return vec!["No matchup context yet.".to_string()];
        };

        let mut hints = Vec::new();
        let today = player.today.to_ascii_lowercase();
        let status = player.status.to_ascii_lowercase();
        let role = player.role.to_ascii_lowercase();
        let notes = player.notes.to_ascii_lowercase();
        let is_pitcher = role.contains("sp")
            || role.contains("rp")
            || role.contains("pitch")
            || role.contains("starter")
            || role.contains("reliever");

        if today.starts_with("vs ") {
            hints.push("Venue: home matchup today.".to_string());
        } else if today.starts_with("@ ") {
            hints.push("Venue: road matchup today.".to_string());
        }

        if let Some(opposing_sp) = Self::extract_opposing_sp(&player.notes) {
            if opposing_sp == "TBD" {
                hints.push("Opponent starter: still TBD.".to_string());
            } else {
                hints.push(format!("Opponent starter: {opposing_sp}."));
            }
        }

        if status.contains("scheduled") || status.contains("pre-game") {
            hints.push("Timing: pregame decision window is open.".to_string());
        } else if status.contains("in progress") {
            hints.push("Timing: matchup is live now.".to_string());
        } else if status.contains("final") {
            hints.push("Timing: game already completed.".to_string());
        }

        if !is_pitcher && notes.contains("opposing sp: tbd") {
            hints.push("Hitter note: lineup context may matter more until the starter is known.".to_string());
        } else if !is_pitcher && today.starts_with("@ ") {
            hints.push("Hitter note: road bats can be a bit more volatile.".to_string());
        } else if !is_pitcher && today.starts_with("vs ") {
            hints.push("Hitter note: home split is often the easier default tie-breaker.".to_string());
        }

        if is_pitcher && today.starts_with("@ ") {
            hints.push("Pitcher note: road starts carry a bit more ratio risk.".to_string());
        } else if is_pitcher && today.starts_with("vs ") {
            hints.push("Pitcher note: home starts are usually the cleaner streaming spot.".to_string());
        }

        if hints.is_empty() {
            hints.push("Watch: matchup context is still limited.".to_string());
        }

        hints
    }

    fn sort_watchlist(&mut self) {
        self.watchlist.sort_by_key(|player| {
            let status = player.status.to_ascii_lowercase();
            let today = player.today.to_ascii_lowercase();

            if status.contains("in progress") || status.contains("manager challenge") {
                (0_u8, player.name.clone())
            } else if status.contains("scheduled")
                || status.contains("pre-game")
                || status.contains("warmup")
            {
                (1_u8, player.name.clone())
            } else if today.contains("no game") || status.contains("off day") {
                (3_u8, player.name.clone())
            } else if status.contains("final") {
                (2_u8, player.name.clone())
            } else {
                (2_u8, player.name.clone())
            }
        });
    }

    fn ensure_valid_selection(&mut self) {
        let indices = self.filtered_indices();
        if indices.is_empty() {
            self.watchlist_state.select(None);
            return;
        }

        let current = self.watchlist_state.selected();
        if current.is_none() || !indices.contains(&current.unwrap_or_default()) {
            self.watchlist_state.select(Some(indices[0]));
        }
    }

    fn filtered_indices(&self) -> Vec<usize> {
        self.watchlist
            .iter()
            .enumerate()
            .filter_map(|(idx, player)| self.matches_filter(player).then_some(idx))
            .collect()
    }

    fn matches_filter(&self, player: &FantasyWatchRow) -> bool {
        let status_match = match self.filter {
            FantasyFilter::All => true,
            FantasyFilter::ActiveToday => {
                let today = player.today.to_ascii_lowercase();
                let status = player.status.to_ascii_lowercase();
                !today.contains("no game") && !status.contains("off day")
            }
        };
        let role = player.role.to_ascii_lowercase();
        let role_match = match self.role_filter {
            FantasyRoleFilter::All => true,
            FantasyRoleFilter::Hitters => {
                !(role.contains("sp")
                    || role.contains("rp")
                    || role.contains("pitch")
                    || role.contains("starter")
                    || role.contains("reliever"))
            }
            FantasyRoleFilter::Pitchers => {
                role.contains("sp")
                    || role.contains("rp")
                    || role.contains("pitch")
                    || role.contains("starter")
                    || role.contains("reliever")
            }
        };

        status_match && role_match
    }

    fn parse_hitter_trends(lines: &[String]) -> Vec<HitterTrend> {
        lines.iter()
            .filter_map(|line| {
                let parts = line.split('|').map(str::trim).collect::<Vec<_>>();
                if parts.len() < 4 {
                    return None;
                }

                let window_days = parts[0].split('d').next()?.trim().parse().ok()?;
                let hr = parts[0]
                    .split(':')
                    .nth(1)?
                    .trim()
                    .split(' ')
                    .next()?
                    .parse()
                    .ok()?;
                let sb = parts[1].split(' ').next()?.parse().ok()?;
                let rbi = parts[2].split(' ').next()?.parse().ok()?;
                let ops = parts[3].split(' ').next()?.parse().ok()?;

                Some(HitterTrend {
                    window_days,
                    hr,
                    sb,
                    rbi,
                    ops,
                })
            })
            .collect()
    }

    fn parse_pitcher_trends(lines: &[String]) -> Vec<PitcherTrend> {
        lines.iter()
            .filter_map(|line| {
                let parts = line.split('|').map(str::trim).collect::<Vec<_>>();
                if parts.len() < 4 {
                    return None;
                }

                let window_days = parts[0].split('d').next()?.trim().parse().ok()?;
                let ip = parts[0]
                    .split(':')
                    .nth(1)?
                    .trim()
                    .split(' ')
                    .next()?
                    .to_string();
                let era = parts[1].split(' ').next()?.parse().ok()?;
                let whip = parts[2].split(' ').next()?.parse().ok()?;
                let strike_outs = parts[3].split(' ').next()?.parse().ok()?;

                Some(PitcherTrend {
                    window_days,
                    ip,
                    era,
                    whip,
                    strike_outs,
                })
            })
            .collect()
    }

    fn extract_opposing_sp(notes: &str) -> Option<String> {
        let marker = "Opposing SP:";
        let (_, suffix) = notes.split_once(marker)?;
        Some(suffix.trim().to_string())
    }

    fn tracked_player_to_row(
        player: &TrackedPlayerConfig,
        game: Option<&Game>,
        settings: &AppSettings,
    ) -> FantasyWatchRow {
        let (today, status, default_note) = match game {
            Some(game) => Self::describe_game(game, player.team.as_deref(), settings),
            None => (
                "No game".to_string(),
                "Off day".to_string(),
                "No scheduled game found for this tracked team today.".to_string(),
            ),
        };

        FantasyWatchRow {
            name: player.name.clone(),
            team: player.team.clone().unwrap_or_else(|| "TBD".to_string()),
            role: player.role.clone().unwrap_or_else(|| "Bench".to_string()),
            today,
            status,
            notes: player.notes.clone().unwrap_or(default_note),
        }
    }

    fn sample_watchlist() -> Vec<FantasyWatchRow> {
        vec![
            FantasyWatchRow {
                name: "Add tracked_players to mlbt.toml".to_string(),
                team: "Setup".to_string(),
                role: "Guide".to_string(),
                today: "Config".to_string(),
                status: "Ready".to_string(),
                notes: "This placeholder row disappears once your watchlist is configured."
                    .to_string(),
            },
            FantasyWatchRow {
                name: "Watch lineup locks".to_string(),
                team: "Today".to_string(),
                role: "Reminder".to_string(),
                today: "Pregame".to_string(),
                status: "Prep".to_string(),
                notes: "Fantasy Home is ready for live lineup and alert data next.".to_string(),
            },
        ]
    }

    fn sample_team_cards() -> Vec<FantasyTeamCard> {
        vec![FantasyTeamCard {
            team: "Add tracked_teams to mlbt.toml".to_string(),
            matchup: "Today cards will appear here".to_string(),
            status: "Ready".to_string(),
            first_pitch: "--".to_string(),
            probable_pitcher: "TBD".to_string(),
        }]
    }

    fn sample_alerts() -> Vec<FantasyAlert> {
        vec![
            FantasyAlert {
                title: "Configure watchlist".to_string(),
                body: "Add tracked_players and tracked_teams in mlbt.toml to populate Fantasy alerts."
                    .to_string(),
            },
            FantasyAlert {
                title: "Pregame ready".to_string(),
                body: "Schedule-based alerts are live now. Lineup and live-event alerts are the next step."
                    .to_string(),
            },
        ]
    }

    fn build_team_cards(
        &self,
        settings: &AppSettings,
        schedule: &ScheduleResponse,
    ) -> Vec<FantasyTeamCard> {
        let mut tracked_teams = settings.tracked_teams.clone();
        tracked_teams.sort_by_key(|team| team.priority.unwrap_or(u8::MAX));

        let mut cards = tracked_teams
            .iter()
            .filter_map(|tracked| {
                let game = Self::find_game(schedule, Some(&tracked.name))?;
                let is_home = Self::same_team_name(&game.teams.home.team.name, &tracked.name);
                let opponent = if is_home {
                    &game.teams.away.team.name
                } else {
                    &game.teams.home.team.name
                };
                let probable_pitcher = if is_home {
                    game.teams.home.probable_pitcher.as_ref()
                } else {
                    game.teams.away.probable_pitcher.as_ref()
                };
                let matchup = if is_home {
                    format!("vs {opponent}")
                } else {
                    format!("@ {opponent}")
                };

                Some(FantasyTeamCard {
                    team: tracked.name.clone(),
                    matchup,
                    status: Self::game_status(game),
                    first_pitch: Self::format_first_pitch(game, settings),
                    probable_pitcher: probable_pitcher
                        .map(|pitcher| pitcher.full_name.clone())
                        .unwrap_or_else(|| "TBD".to_string()),
                })
            })
            .collect::<Vec<_>>();

        if cards.is_empty() {
            cards = Self::sample_team_cards();
        }

        cards
    }

    fn build_alerts(
        &self,
        settings: &AppSettings,
        schedule: &ScheduleResponse,
    ) -> Vec<FantasyAlert> {
        let mut alerts = Vec::new();

        if settings.alert_preferences.lineups {
            for player in &settings.tracked_players {
                let game = Self::find_game(schedule, player.team.as_deref());
                let Some(game) = game else {
                    continue;
                };
                let first_pitch = Self::format_first_pitch(game, settings);
                let status = Self::game_status(game);
                alerts.push(FantasyAlert {
                    title: format!("Watch {}", player.name),
                    body: format!(
                        "{} | {} | first pitch {}",
                        player.team.clone().unwrap_or_else(|| "Unknown team".to_string()),
                        status,
                        first_pitch
                    ),
                });
            }
        }

        if settings.alert_preferences.scoring_plays {
            for team in &self.team_cards {
                if team.status.contains("Progress") || team.status.contains("Final") {
                    alerts.push(FantasyAlert {
                        title: format!("{} update", team.team),
                        body: format!(
                            "{} | {} | SP {}",
                            team.matchup, team.status, team.probable_pitcher
                        ),
                    });
                }
            }
        }

        if settings.alert_preferences.closer_changes {
            for team in &self.team_cards {
                if team.status.contains("Final") {
                    alerts.push(FantasyAlert {
                        title: format!("Bullpen check: {}", team.team),
                        body: format!(
                            "{} finished. Review save/blown save usage after the game.",
                            team.matchup
                        ),
                    });
                }
            }
        }

        if alerts.is_empty() {
            alerts = Self::sample_alerts();
        }

        alerts.truncate(6);
        alerts
    }

    fn build_live_alert(
        &self,
        settings: &AppSettings,
        play: &Play,
        live_data: &LiveResponse,
    ) -> Option<FantasyAlert> {
        let team_name = if play.about.is_top_inning {
            &live_data.game_data.teams.away.name
        } else {
            &live_data.game_data.teams.home.name
        };
        let batter = &play.matchup.batter.full_name;
        let pitcher = &play.matchup.pitcher.full_name;
        let result_type = play.result.event_type.clone().unwrap_or_default();
        let description = play.result.description.clone().unwrap_or_default();

        if result_type == "home_run" {
            return Some(FantasyAlert {
                title: format!("HR: {batter}"),
                body: format!(
                    "{} | {} | vs {}",
                    team_name,
                    Self::score_line(play),
                    pitcher
                ),
            });
        }

        if let Some(sb_runner) = play
            .play_events
            .iter()
            .find_map(|event| match event.details.event_type.as_deref() {
                Some(kind) if kind.starts_with("stolen_base_") => {
                    event.details.description.clone().or_else(|| Some(kind.to_string()))
                }
                _ => None,
            })
        {
            return Some(FantasyAlert {
                title: format!("SB chance hit: {batter}"),
                body: format!("{team_name} | {sb_runner} | {}", Self::score_line(play)),
            });
        }

        if let Some(change) = play
            .play_events
            .iter()
            .find(|event| event.details.event_type.as_deref() == Some("pitching_substitution"))
            .and_then(|event| event.details.description.clone())
        {
            if let Some((pitcher_name, saves, holds)) =
                Self::current_defensive_pitcher(live_data, play.about.is_top_inning)
            {
                if settings.alert_preferences.closer_changes && saves >= 5 {
                    return Some(FantasyAlert {
                        title: format!("Closer in: {}", Self::team_short_label(team_name)),
                        body: format!("{pitcher_name} enters | {change}"),
                    });
                }
                if settings.alert_preferences.closer_changes && holds >= 5 {
                    return Some(FantasyAlert {
                        title: format!("Setup arm in: {}", Self::team_short_label(team_name)),
                        body: format!("{pitcher_name} enters | {change}"),
                    });
                }
            }
            if settings.alert_preferences.closer_changes
                && let Some((bullpen_team, margin, inning)) =
                    Self::late_inning_bullpen_context(play, live_data)
            {
                if (1..=3).contains(&margin) {
                    return Some(FantasyAlert {
                        title: format!("Closer watch: {}", Self::team_short_label(&bullpen_team)),
                        body: format!("{change} | Save chance live in the {inning}th"),
                    });
                }
                if margin == 0 {
                    return Some(FantasyAlert {
                        title: format!("High leverage: {}", Self::team_short_label(&bullpen_team)),
                        body: format!("{change} | Tie game bullpen move in the {inning}th"),
                    });
                }
            }
            return Some(FantasyAlert {
                title: format!("Pitching change: {}", Self::team_short_label(team_name)),
                body: change,
            });
        }

        if settings.alert_preferences.closer_changes
            && play.about.is_scoring_play.unwrap_or(false)
            && let Some((leader, margin, inning)) = Self::late_inning_save_context(play, live_data)
            && (1..=3).contains(&margin)
        {
            return Some(FantasyAlert {
                title: format!("Save chance opens: {}", Self::team_short_label(&leader)),
                body: format!(
                    "{} | {}th inning | {}-run game",
                    description,
                    inning,
                    margin
                ),
            });
        }

        if settings.alert_preferences.scoring_plays && play.about.is_scoring_play.unwrap_or(false) {
            return Some(FantasyAlert {
                title: format!("Scoring play: {batter}"),
                body: format!("{description} | {}", Self::score_line(play)),
            });
        }

        None
    }

    fn team_short_label(name: &str) -> &str {
        name
    }

    fn current_defensive_pitcher(
        live_data: &LiveResponse,
        defense_is_home: bool,
    ) -> Option<(String, i64, i64)> {
        let teams = live_data.live_data.boxscore.teams.as_ref()?;
        let defense = if defense_is_home {
            &teams.home
        } else {
            &teams.away
        };

        defense.players.values().find_map(|player| {
            let is_current = player
                .game_status
                .as_ref()
                .and_then(|status| status.is_current_pitcher)
                .unwrap_or(false);
            if !is_current {
                return None;
            }

            Some((
                player.person.full_name.clone(),
                player.season_stats.pitching.saves.unwrap_or(0),
                player.season_stats.pitching.holds.unwrap_or(0),
            ))
        })
    }

    fn late_inning_bullpen_context(play: &Play, live_data: &LiveResponse) -> Option<(String, u8, u8)> {
        let inning = play.about.inning;
        if inning < 8 {
            return None;
        }

        let away_score = play.result.away_score.unwrap_or(0);
        let home_score = play.result.home_score.unwrap_or(0);
        let defense_is_home = play.about.is_top_inning;
        let (defense_team, defense_score, offense_score) = if defense_is_home {
            (
                live_data.game_data.teams.home.name.clone(),
                home_score,
                away_score,
            )
        } else {
            (
                live_data.game_data.teams.away.name.clone(),
                away_score,
                home_score,
            )
        };

        Some((defense_team, defense_score.saturating_sub(offense_score), inning))
    }

    fn late_inning_save_context(play: &Play, live_data: &LiveResponse) -> Option<(String, u8, u8)> {
        let inning = play.about.inning;
        if inning < 8 {
            return None;
        }

        let away_score = play.result.away_score.unwrap_or(0);
        let home_score = play.result.home_score.unwrap_or(0);
        if away_score == home_score {
            return None;
        }

        if home_score > away_score {
            Some((
                live_data.game_data.teams.home.name.clone(),
                home_score - away_score,
                inning,
            ))
        } else {
            Some((
                live_data.game_data.teams.away.name.clone(),
                away_score - home_score,
                inning,
            ))
        }
    }

    fn score_line(play: &Play) -> String {
        format!(
            "{}-{}",
            play.result.away_score.unwrap_or(0),
            play.result.home_score.unwrap_or(0)
        )
    }

    fn describe_game(
        game: &Game,
        team_name: Option<&str>,
        settings: &AppSettings,
    ) -> (String, String, String) {
        let tracked = team_name.unwrap_or_default();
        let is_home = Self::same_team_name(&game.teams.home.team.name, tracked);
        let opponent = if is_home {
            &game.teams.away.team.name
        } else {
            &game.teams.home.team.name
        };
        let opponent_pitcher = if is_home {
            game.teams.away.probable_pitcher.as_ref()
        } else {
            game.teams.home.probable_pitcher.as_ref()
        };

        let today = if is_home {
            format!("vs {opponent}")
        } else {
            format!("@ {opponent}")
        };
        let status = Self::game_status(game);
        let note = format!(
            "{} at {} | Opposing SP: {}",
            status,
            Self::format_first_pitch(game, settings),
            opponent_pitcher
                .map(|pitcher| pitcher.full_name.clone())
                .unwrap_or_else(|| "TBD".to_string())
        );
        (today, status, note)
    }

    fn find_game<'a>(schedule: &'a ScheduleResponse, team_name: Option<&str>) -> Option<&'a Game> {
        let team_name = team_name?;
        schedule
            .dates
            .iter()
            .flat_map(|date| date.games.iter().flatten())
            .find(|game| {
                Self::same_team_name(&game.teams.home.team.name, team_name)
                    || Self::same_team_name(&game.teams.away.team.name, team_name)
            })
    }

    fn same_team_name(left: &str, right: &str) -> bool {
        Self::normalize_team_name(left) == Self::normalize_team_name(right)
    }

    fn normalize_team_name(name: &str) -> String {
        name.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    }

    fn game_status(game: &Game) -> String {
        game.status
            .detailed_state
            .clone()
            .unwrap_or_else(|| "Scheduled".to_string())
    }

    fn format_first_pitch(game: &Game, settings: &AppSettings) -> String {
        DateTime::parse_from_rfc3339(&game.game_date)
            .map(|dt| dt.with_timezone(&settings.timezone).format("%-I:%M %p").to_string())
            .unwrap_or_else(|_| game.game_date.clone())
    }
}

#[derive(Debug)]
struct HitterTrend {
    window_days: u8,
    hr: u16,
    sb: u16,
    rbi: u16,
    ops: f32,
}

#[derive(Debug)]
struct PitcherTrend {
    window_days: u8,
    ip: String,
    era: f32,
    whip: f32,
    strike_outs: u16,
}
