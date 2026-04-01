use crate::state::fantasy::{FantasySection, FantasyState};
use tui::layout::{Alignment, Constraint, Layout, Rect};
use tui::prelude::*;
use tui::widgets::{Block, Borders, Cell, Paragraph, Row, StatefulWidget, Table, Widget};

const WATCHLIST_HEADER: [&str; 5] = ["Player", "Team", "Role", "Today", "Status"];

pub struct FantasyWidget;

impl StatefulWidget for FantasyWidget {
    type State = FantasyState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let [summary, content] =
            Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);
        let [watchlist, lower] =
            Layout::vertical([Constraint::Percentage(46), Constraint::Percentage(54)]).areas(content);
        let [detail, trends, alerts] = Layout::horizontal([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .areas(lower);

        render_summary(summary, buf, state);
        render_watchlist(watchlist, buf, state);
        render_detail(detail, buf, state);
        render_trends(trends, buf, state);
        render_alerts(alerts, buf, state);
    }
}

fn render_summary(area: Rect, buf: &mut Buffer, state: &FantasyState) {
    let active = match state.section {
        FantasySection::Home => "Home",
        FantasySection::Watchlist => "Watchlist",
    };
    let [overview_area, teams_area] =
        Layout::vertical([Constraint::Length(10), Constraint::Fill(1)]).areas(area);
    let teams = if state.team_cards.is_empty() {
        "Add tracked_teams in mlbt.toml".to_string()
    } else {
        state
            .team_cards
            .iter()
            .map(|team| {
                format!(
                    "{}\n{} | {} | {}\nSP: {}",
                    team.team,
                    team.matchup,
                    team.first_pitch,
                    team.status,
                    team.probable_pitcher
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let preferences = [
        ("Lineups", state.alert_preferences.lineups),
        ("Scoring", state.alert_preferences.scoring_plays),
        ("Closer", state.alert_preferences.closer_changes),
        ("Milestones", state.alert_preferences.player_milestones),
    ]
    .into_iter()
    .map(|(label, enabled)| format!("[{}] {label}", if enabled { "x" } else { " " }))
    .collect::<Vec<_>>()
    .join("\n");

    Paragraph::new(format!(
        "Fantasy MVP\n\nActive section: {active}\nTracked players: {}\nTracked teams: {}\n\nAlert prefs\n{}",
        state.watchlist.len(),
        state.team_cards.len(),
        preferences
    ))
    .alignment(Alignment::Left)
    .block(
        Block::default()
            .title("Overview")
            .borders(Borders::ALL)
            .border_style(section_style(state.section == FantasySection::Home)),
    )
    .wrap(tui::widgets::Wrap { trim: true })
    .render(overview_area, buf);

    Paragraph::new(teams)
        .alignment(Alignment::Left)
        .block(Block::default().title("Today").borders(Borders::ALL))
        .wrap(tui::widgets::Wrap { trim: true })
        .render(teams_area, buf);
}

fn render_watchlist(area: Rect, buf: &mut Buffer, state: &mut FantasyState) {
    let header = Row::new(WATCHLIST_HEADER.map(Cell::from))
        .style(Style::default().add_modifier(Modifier::BOLD));
    let rows = state.filtered_watchlist().into_iter().map(|(_, player)| {
        Row::new([
            Cell::from(player.name.clone()),
            Cell::from(player.team.clone()),
            Cell::from(player.role.clone()),
            Cell::from(player.today.clone()),
            Cell::from(player.status.clone()),
        ])
    });

    StatefulWidget::render(
        Table::new(
            rows,
            [
                Constraint::Percentage(40),
                Constraint::Percentage(14),
                Constraint::Percentage(14),
                Constraint::Percentage(18),
                Constraint::Percentage(14),
            ],
        )
        .header(header)
        .block(
            Block::default()
                .title(format!(
                    "Watchlist [{} | {}]",
                    state.filter_label(),
                    state.role_filter_label()
                ))
                .borders(Borders::ALL)
                .border_style(section_style(state.section == FantasySection::Watchlist)),
        )
        .row_highlight_style(Style::default().bg(Color::Blue).fg(Color::Black)),
        area,
        buf,
        &mut state.watchlist_state,
    );
}

fn render_detail(area: Rect, buf: &mut Buffer, state: &FantasyState) {
    let decision_hints = state.selected_player_decision_hints().join("\n");
    let matchup_hints = state.selected_player_matchup_hints().join("\n");
    let detail = if let Some(player) = state.selected_player() {
        format!(
            "Player\n{}\n\nTeam\n{}\n\nRole\n{}\n\nToday\n{}\n\nCurrent status\n{}\n\nStart/Sit\n{}\n\nMatchup\n{}\n\nNotes\n{}",
            player.name,
            player.team,
            player.role,
            player.today,
            player.status,
            decision_hints,
            matchup_hints,
            if player.notes.is_empty() {
                "No notes yet. Live lineup and matchup details will land here."
            } else {
                &player.notes
            }
        )
    } else {
        "No tracked players yet.\n\nAdd entries to tracked_players in mlbt.toml and they will show up here.".to_string()
    };

    Paragraph::new(detail)
        .alignment(Alignment::Left)
        .block(Block::default().title("Player").borders(Borders::ALL))
        .wrap(tui::widgets::Wrap { trim: true })
        .render(area, buf);
}

fn render_trends(area: Rect, buf: &mut Buffer, state: &FantasyState) {
    let trends = state.selected_player_trends().join("\n\n");

    Paragraph::new(trends)
        .alignment(Alignment::Left)
        .block(Block::default().title("Trends").borders(Borders::ALL))
        .wrap(tui::widgets::Wrap { trim: true })
        .render(area, buf);
}

fn render_alerts(area: Rect, buf: &mut Buffer, state: &FantasyState) {
    let alerts = state
        .alerts
        .iter()
        .map(|alert| format!("{}\n{}", alert.title, alert.body))
        .collect::<Vec<_>>()
        .join("\n\n");

    Paragraph::new(alerts)
        .alignment(Alignment::Left)
        .block(Block::default().title("Alerts").borders(Borders::ALL))
        .wrap(tui::widgets::Wrap { trim: true })
        .render(area, buf);
}

fn section_style(active: bool) -> Style {
    if active {
        Style::default().fg(Color::Blue)
    } else {
        Style::default()
    }
}
