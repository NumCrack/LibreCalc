// SPDX-License-Identifier: GPL-3.0-only

use crate::{App, Graph, message};
use alloc::{format, string::String, vec, vec::Vec};
use graphite_plot::{CURVES, Plot, Window, tick_label, tick_step};
use graphite_ui::{Align, Font, Ui, text_size};
use librecalc_i18n::Lang;
use librecalc_numeric::format as show;

const WIDTH: i16 = 320;
const HEIGHT: i16 = 136;
const BINS: usize = 100;

pub fn bins(app: &App) -> [f64; 2] {
    let one = app.analysis[app.selected].one.as_ref().ok();
    let (min, max) = one.map_or((0.0, 1.0), |one| (one.min, one.max));
    let width = app.bins[1].unwrap_or(if max > min {
        tick_step(min, max, 8.0)
    } else {
        1.0
    });
    let start = app.bins[0].unwrap_or(libm::floor(min / width) * width);
    [start, width]
}

pub fn screen(app: &mut App, ui: &mut Ui, s: Lang) {
    let info = match app.graph {
        Graph::Histogram => histogram(app, ui, s),
        Graph::Box => box_plots(app, ui, s),
        Graph::Scatter => scatter(app, ui, s),
    };
    let color = CURVES[app.selected];
    match info {
        Ok(info) => {
            ui.row()
                .padding(12, 2)
                .gap(8)
                .align(Align::Center)
                .show(|ui| {
                    let name = format!("{} {}", s.t("statistics.series"), app.selected + 1);
                    ui.text(&name).font(Font::SmallStrong).color(color);
                    ui.text(&info).font(Font::Small);
                });
        }
        Err(error) => {
            let label = format!("« {} {} »", s.t("statistics.series"), app.selected + 1);
            ui.row()
                .padding(14, 2)
                .show(|ui| _ = ui.text(&label).font(Font::SmallStrong).color(color));
            message(ui, s, error);
        }
    }
}

fn histogram(app: &mut App, ui: &mut Ui, s: Lang) -> Result<String, crate::Error> {
    let analysis = &app.analysis[app.selected];
    let Some(&(max, _)) = analysis.weighted.last() else {
        return Err(analysis.one.err().unwrap_or(crate::Error::Empty));
    };
    let [start, width] = bins(app);
    let count = (libm::floor((max - start) / width).max(0.0) as usize + 1).min(BINS);
    let mut counts = vec![0.0; count];
    for &(x, n) in &analysis.weighted {
        let bin = libm::floor((x - start) / width);
        if bin >= 0.0 && (bin as usize) < count {
            counts[bin as usize] += n;
        }
    }
    let top = counts.iter().fold(1e-9f64, |m, &c| m.max(c));
    app.trace = app.trace.min(count - 1);
    let end = start + count as f64 * width;
    let margin = 0.6 * width;
    let window = Window::new(start - margin, end + margin, -0.2 * top, 1.15 * top);
    let mut plot = Plot::new(WIDTH, HEIGHT, window, &ui.theme);
    let color = CURVES[app.selected];
    for (bin, &n) in counts.iter().enumerate() {
        let left = start + bin as f64 * width;
        let alpha = if bin == app.trace { 255 } else { 140 };
        plot.bar(color, alpha, (left, 0.0), (left + width, n));
    }
    ui.shapes(WIDTH, HEIGHT, plot.finish());
    let left = start + app.trace as f64 * width;
    let n = counts[app.trace];
    Ok(format!(
        "[{}; {}[   {}: {}",
        show(left, 6),
        show(left + width, 6),
        s.t("statistics.count"),
        show(n, 6)
    ))
}

fn box_plots(app: &mut App, ui: &mut Ui, s: Lang) -> Result<String, crate::Error> {
    let lanes: Vec<(usize, crate::OneVar)> = (0..3)
        .filter_map(|series| Some((series, app.analysis[series].one.ok()?)))
        .collect();
    if lanes.is_empty() {
        return Err(app.analysis[app.selected]
            .one
            .err()
            .unwrap_or(crate::Error::Empty));
    }
    let low = lanes
        .iter()
        .fold(f64::INFINITY, |m, lane| m.min(lane.1.min));
    let high = lanes
        .iter()
        .fold(f64::NEG_INFINITY, |m, lane| m.max(lane.1.max));
    let mut window = Window::default();
    window.fit([(low, 0.0), (high, 1.0)].into_iter());
    (window.y_min, window.y_max) = (-0.45, lanes.len() as f64);
    let mut plot = Plot::blank(WIDTH, HEIGHT, window, &ui.theme);
    let colors = plot.colors;
    let step = tick_step(window.x_min, window.x_max, f64::from(WIDTH) / 60.0);
    let mut tick = libm::ceil(window.x_min / step) * step;
    while tick <= window.x_max {
        plot.vertical(colors.grid, tick);
        let label = tick_label(tick, step);
        let size = text_size(&label, Font::Small);
        let column = libm::round(window.column(tick, WIDTH)) as i16 - size.width / 2;
        if column >= 0 && column + size.width <= WIDTH {
            plot.text_at(
                &label,
                column,
                HEIGHT - size.height - 1,
                Font::Small,
                colors.label,
            );
        }
        tick += step;
    }
    plot.horizontal(colors.axis, 0.0);
    let half = 0.22;
    let mut traced = None;
    for (lane, &(series, one)) in lanes.iter().enumerate() {
        let (color, y) = (CURVES[series], lanes.len() as f64 - lane as f64 - 0.5);
        plot.bar(color, 60, (one.q1, y - half), (one.q3, y + half));
        let outline = [
            (one.q1, y - half),
            (one.q3, y - half),
            (one.q3, y + half),
            (one.q1, y + half),
            (one.q1, y - half),
        ];
        plot.polyline(color, &outline);
        plot.segment(color, (one.median, y - half), (one.median, y + half));
        plot.segment(color, (one.min, y), (one.q1, y));
        plot.segment(color, (one.q3, y), (one.max, y));
        for end in [one.min, one.max] {
            plot.segment(color, (end, y - half / 2.0), (end, y + half / 2.0));
        }
        if series == app.selected {
            traced = Some((one, y));
        }
    }
    app.trace = app.trace.min(4);
    let info = traced.map(|(one, y)| {
        let value = [one.min, one.q1, one.median, one.q3, one.max][app.trace];
        plot.cursor(CURVES[app.selected], value, y);
        format!(
            "{} = {}",
            s.list("statistics.box")[app.trace],
            show(value, 6)
        )
    });
    ui.shapes(WIDTH, HEIGHT, plot.finish());
    Ok(info.unwrap_or_else(|| s.list("statistics.errors")[crate::Error::Empty as usize].into()))
}

fn scatter(app: &mut App, ui: &mut Ui, _s: Lang) -> Result<String, crate::Error> {
    let all = app
        .analysis
        .iter()
        .flat_map(|analysis| analysis.points.iter().copied());
    if all.clone().next().is_none() {
        return Err(crate::Error::Empty);
    }
    let mut window = Window::default();
    window.fit(all);
    let mut plot = Plot::new(WIDTH, HEIGHT, window, &ui.theme);
    for (series, analysis) in app.analysis.iter().enumerate() {
        let color = CURVES[series];
        for &(x, y) in &analysis.points {
            plot.cross(color, x, y);
        }
        if let Ok(fit) = &analysis.fit {
            plot.curve(color, &mut |x| fit.eval(x));
        }
    }
    let mut points = app.analysis[app.selected].points.clone();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    app.trace = app.trace.min(points.len().saturating_sub(1));
    let info = points.get(app.trace).map(|&(x, y)| {
        plot.cursor(CURVES[app.selected], x, y);
        format!("x = {}   y = {}", show(x, 6), show(y, 6))
    });
    ui.shapes(WIDTH, HEIGHT, plot.finish());
    info.ok_or(crate::Error::Empty)
}
