//! The "Tiến trình" page: every Process, searchable and sortable; the
//! current user's can be killed after a confirmation.

use std::cmp::Ordering;

use nsh_base::data_table::{
    DataTableAlign, DataTableColumn, DataTableRows, DataTableSelection, DataTableSort, DataTableSortDirection,
};
use nsh_base::{alert_dialog, button, data_table, input, theme};
use nsh_core::prelude::*;
use sysmon_core::sample::Process;
use sysmon_core::{KillError, kill_process, units};

use crate::monitor::Monitor;
use crate::strings;

const COLUMNS: [(&str, &str, bool); 6] = [
    ("name", strings::COL_NAME, false),
    ("pid", strings::COL_PID, true),
    ("user", strings::COL_USER, false),
    ("cpu", strings::COL_CPU, true),
    ("memory", strings::COL_MEMORY, true),
    ("disk", strings::COL_DISK, true),
];

fn columns() -> Vec<DataTableColumn> {
    COLUMNS
        .iter()
        .map(|&(key, title, numeric)| {
            let mut c = DataTableColumn::default();
            c.key = key.into();
            c.title = Some(title.into());
            c.sortable = true;
            match key {
                "name" => c.grow = Some(1.0),
                // A number on the left, beside the user's name on its right.
                "pid" => c.width = Some(px(90.0)),
                _ if numeric => c.align = DataTableAlign::End,
                _ => {}
            }
            c
        })
        .collect()
}

fn disk_rate(p: &Process) -> f64 {
    p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec
}

/// The processes whose name contains `query` (any case), sorted.
pub fn visible(processes: &[Process], query: &str, sort: &DataTableSort) -> Vec<Process> {
    let query = query.trim().to_lowercase();
    let mut list: Vec<Process> =
        processes.iter().filter(|p| query.is_empty() || p.name.to_lowercase().contains(&query)).cloned().collect();
    let by = |a: &Process, b: &Process| -> Ordering {
        match sort.key.as_ref() {
            "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            "pid" => a.pid.cmp(&b.pid),
            "user" => a.user.cmp(&b.user),
            "memory" => a.memory_bytes.cmp(&b.memory_bytes),
            "disk" => disk_rate(a).total_cmp(&disk_rate(b)),
            _ => a.cpu_percent.total_cmp(&b.cpu_percent),
        }
    };
    list.sort_by(|a, b| {
        let o = by(a, b).then(a.pid.cmp(&b.pid));
        if sort.direction == DataTableSortDirection::Descending { o.reverse() } else { o }
    });
    list
}

fn rows(list: &[Process]) -> DataTableRows {
    DataTableRows::new(list.len())
        .texts("name", list.iter().map(|p| p.name.clone()))
        .texts("pid", list.iter().map(|p| p.pid.to_string()))
        .texts("user", list.iter().map(|p| p.user.clone().unwrap_or_default()))
        .texts("cpu", list.iter().map(|p| format!("{:.1}%", p.cpu_percent)))
        .texts("memory", list.iter().map(|p| units::bytes(p.memory_bytes)))
        .texts("disk", list.iter().map(|p| units::rate(disk_rate(p))))
}

fn default_sort() -> DataTableSort {
    let mut sort = DataTableSort::default();
    sort.key = "cpu".into();
    sort.direction = DataTableSortDirection::Descending;
    sort
}

pub fn processes_page() -> impl IntoElement {
    let m = Monitor::get();
    let query = signal(String::new());
    let sort = signal(default_sort());
    // The chosen Process, by pid: rows move as the list refreshes.
    let chosen = signal(None::<u32>);
    let message = signal(String::new());

    let list = computed(move || {
        let q = query.get();
        sort.with(|sort| m.with_latest(|s| s.map(|s| visible(&s.processes, &q, sort)).unwrap_or_default()))
    });
    let chosen_process = move || chosen.get().and_then(|pid| list.with(|l| l.iter().find(|p| p.pid == pid).cloned()));
    let selection = move || {
        let pid = chosen.get()?;
        let row = list.with(|l| l.iter().position(|p| p.pid == pid))? as u32;
        let mut s = DataTableSelection::default();
        s.row = Some(row);
        Some(s)
    };

    let kill = move || {
        let Some(p) = chosen_process() else { return };
        if !p.owned_by_current_user {
            message.set(strings::KILL_NOT_OWNED.into());
            return;
        }
        let answer = alert_dialog()
            .title(format!("Kết thúc {} (PID {})?", p.name, p.pid))
            .description("Dữ liệu chưa lưu của tiến trình này sẽ bị mất.")
            .cancel("cancel", strings::KILL_CANCEL)
            .destructive("kill", strings::KILL)
            .show();
        spawn(async move {
            if !answer.await.is_ok_and(|r| r.action.as_deref() == Some("kill")) {
                return;
            }
            let result = blocking(move || kill_process(p.pid)).await.unwrap_or(Err(KillError::Failed));
            message.set(match result {
                Ok(()) => format!("Đã kết thúc {} (PID {}).", p.name, p.pid),
                Err(KillError::NotOwned) => strings::KILL_NOT_OWNED.into(),
                Err(KillError::NotFound) => strings::KILL_NOT_FOUND.into(),
                Err(KillError::Failed) => strings::KILL_FAILED.into(),
            });
            chosen.set(None);
        });
    };

    view()
        .flex_1()
        .p_4()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    input()
                        .test_id("process-search")
                        .placeholder(strings::SEARCH_PROCESSES)
                        .value(move || query.get())
                        .on_change(move |v: &str| query.set(v.to_owned()))
                        .w(px(280.0))
                        .h(px(32.0))
                        .px_3()
                        .rounded_md()
                        .border_1()
                        .border_color(move || theme().input),
                )
                .child(text(move || format!("{} tiến trình", list.with(Vec::len))).text_sm().text_color(move || theme().muted_foreground))
                .child(view().flex_1())
                .child(text(move || message.get()).text_sm())
                .child(
                    button()
                        .test_id("kill")
                        .disabled(move || !chosen_process().is_some_and(|p| p.owned_by_current_user))
                        .on_press(kill)
                        .px_3()
                        .h(px(32.0))
                        .justify_center()
                        .rounded_md()
                        .bg(move || theme().destructive)
                        .disabled_style(|s| s.opacity(0.4))
                        .child(text(strings::KILL).text_sm().text_color(rgb(0xffffff))),
                ),
        )
        .child(
            data_table()
                .test_id("processes")
                .flex_1()
                .columns(columns())
                .data(move || list.with(|l| rows(l)))
                .sort(move || Some(sort.get()))
                .stripe(true)
                .selection(selection)
                .on_sort_change(move |s: &Option<DataTableSort>| sort.set(s.clone().unwrap_or_else(default_sort)))
                .on_selection_change(move |s: &Option<DataTableSelection>| {
                    let pid = s.as_ref().and_then(|s| s.row).and_then(|row| list.with_untracked(|l| l.get(row as usize).map(|p| p.pid)));
                    chosen.set(pid);
                    message.set(String::new());
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str, cpu: f32, mem: u64) -> Process {
        Process { pid, name: name.into(), cpu_percent: cpu, memory_bytes: mem, ..Default::default() }
    }

    #[test]
    fn filters_by_name_and_sorts() {
        let all = [p(1, "Firefox", 5.0, 300), p(2, "firefox-bin", 9.0, 100), p(3, "code", 20.0, 200)];
        let by_cpu = default_sort();
        let pids: Vec<u32> = visible(&all, "FIRE", &by_cpu).iter().map(|p| p.pid).collect();
        assert_eq!(pids, [2, 1]);
        let mut by_memory = DataTableSort::default();
        by_memory.key = "memory".into();
        by_memory.direction = DataTableSortDirection::Ascending;
        let pids: Vec<u32> = visible(&all, "", &by_memory).iter().map(|p| p.pid).collect();
        assert_eq!(pids, [2, 3, 1]);
    }
}
