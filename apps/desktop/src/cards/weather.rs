//! A weather observation and the days supplied with it. The answer stays a snapshot, even when reopened later.
use super::{Answer, frame, spec};
use crate::look::{Look, glyph};
use bruh_core::ui::{Forecast, Weather};
use gpui::{prelude::*, *};
use std::time::Instant;

pub struct State { data: Weather, since: Option<Instant> }
impl State { pub fn new(data: Weather) -> State { State { data, since: None } } }

/// Only local artwork, never a path or SVG from the model. Unknown conditions keep a neutral thermometer.
fn symbol(word: &str) -> Option<&'static str> {
    use phosphor_svgs::style::duotone::*;
    Some(match word.trim().to_lowercase().as_str() {
        "sun" | "sunny" | "soleado" | "sol" | "晴" => SUN,
        "moon" | "clear_night" | "noche despejada" => MOON_STARS,
        "partly_cloudy" | "partly cloudy" | "parcialmente nublado" | "晴间多云" => CLOUD_SUN,
        "cloud" | "cloudy" | "overcast" | "nublado" | "cubierto" | "多云" | "阴" => CLOUD,
        "rain" | "rainy" | "drizzle" | "showers" | "lluvia" | "llovizna" | "雨" | "小雨" => CLOUD_RAIN,
        "storm" | "thunderstorm" | "tormenta" | "tormenta eléctrica" | "雷雨" => CLOUD_LIGHTNING,
        "snow" | "snowy" | "nieve" | "雪" => CLOUD_SNOW,
        "fog" | "mist" | "foggy" | "niebla" | "neblina" | "雾" => CLOUD_FOG,
        "wind" | "windy" | "viento" | "ventoso" | "大风" => WIND,
        _ => return None,
    })
}

fn sky(icon: Option<&str>, condition: Option<&str>, size: f32, l: Look) -> impl IntoElement {
    use phosphor_svgs::style::duotone::{SUN, THERMOMETER};
    let art = icon.and_then(symbol).or_else(|| condition.and_then(symbol)).unwrap_or(THERMOMETER);
    svg().data(art.as_bytes()).size(px(size)).flex_none().text_color(if art == SUN { l.wait } else { l.hue })
}

fn degrees(n: f64) -> String { format!("{}°", spec::number(n, 2)) }

/// Label even a single reading, so a high on its own is never mistaken for a low.
fn extremes(min: Option<f64>, max: Option<f64>, l: Look) -> Option<Div> {
    if min.is_none() && max.is_none() { return None; }
    let label = |what: &'static str, n| div().flex().items_center().gap(px(4.0)).text_color(l.soft).child(what)
        .child(div().text_color(l.ink).font_weight(FontWeight::MEDIUM).child(degrees(n)));
    Some(div().flex().flex_wrap().gap_x(px(12.0)).text_size(px(12.0)).line_height(px(16.0))
        .children(min.map(|n| label(t!("Mín."), n))).children(max.map(|n| label(t!("Máx."), n))))
}

/// Only complete ranges share a scale. A single distinct temperature needs no scale.
fn extent(days: &[Forecast]) -> Option<(f64, f64)> {
    let (lo, hi) = days.iter().filter_map(|d| d.min.zip(d.max)).reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))?;
    (hi > lo).then_some((lo, hi))
}

fn forecast(day: &Forecast, scale: Option<(f64, f64)>, l: Look) -> Div {
    let reading = match (day.min.zip(day.max), scale) {
        (Some((min, max)), Some((lo, hi))) => {
            let position = |n: f64| ((n - lo) / (hi - lo)) as f32;
            let bar = div().relative().min_w_0().flex_1().h(px(5.0)).rounded_full().bg(l.ink.opacity(0.09))
                .child(div().absolute().top_0().h_full().rounded_full().left(relative(position(min))).right(relative(1.0 - position(max)))
                    .bg(linear_gradient(90.0, linear_color_stop(l.hue, 0.0), linear_color_stop(l.wait, 1.0)))
                    .when(min == max, |d| d.w(px(5.0)).ml(px(-2.5))));
            let value = |n| div().w(px(52.0)).flex_none().child(degrees(n));
            Some(div().flex().w_full().items_center().gap(px(7.0)).text_size(px(12.0)).line_height(px(16.0))
                .child(value(min).text_right().text_color(l.soft)).child(bar).child(value(max).font_weight(FontWeight::SEMIBOLD)))
        }
        _ => extremes(day.min, day.max, l),
    };
    // Each half takes its own line if the actual chat column is narrow, even inside a large window.
    div().w_full().border_t_1().border_color(l.line).py(px(7.0)).flex().flex_wrap().items_center().gap_x(px(8.0)).gap_y(px(4.0))
        .child(div().flex().flex_grow(1.0).w(px(126.0)).min_w_0().items_center().gap(px(9.0))
            .child(sky(day.icon.as_deref(), day.condition.as_deref(), 21.0, l))
            .child(div().flex_1().min_w_0().flex().flex_col().line_height(px(16.0))
                .child(div().truncate().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(day.day.clone()))
                .children(day.condition.clone().map(|s| div().line_clamp(2).text_size(px(11.5)).text_color(l.soft).child(s)))))
        .children(reading.map(|r| div().flex().flex_grow(1.0).w(px(165.0)).min_w_0().justify_end().child(r)))
}

pub fn card(state: &mut State, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = frame::arrive(&mut state.since, window, cx);
    let w = &state.data;
    let location = div().flex().items_center().gap(px(6.0))
        .child(glyph("map-pin", 15.0, l.soft))
        .child(div().flex_1().min_w_0().line_clamp(2).text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(w.location.clone()))
        .children(w.as_of.clone().map(|time| div().max_w(relative(0.45)).truncate().text_size(px(11.5)).line_height(px(16.0)).text_color(l.soft).child(time)));
    let current = div().flex().flex_wrap().items_center().gap_x(px(18.0)).gap_y(px(5.0)).py(px(4.0))
        .child(div().flex().items_center().gap(px(9.0)).max_w_full()
            .child(sky(w.icon.as_deref(), Some(&w.condition), 40.0, l))
            .child(div().text_size(px(32.0)).line_height(px(39.0)).font_weight(FontWeight::MEDIUM).child(format!("{}{}", spec::number(w.temp, 2), w.unit))))
        .child(div().flex().flex_col().flex_grow(1.0).w(px(142.0)).min_w_0().gap(px(2.0))
            .child(div().line_clamp(2).text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).child(w.condition.clone()))
            .children(extremes(w.min, w.max, l)));
    let scale = extent(&w.daily);
    let days = (!w.daily.is_empty()).then(|| div().w_full().flex().flex_col().children(w.daily.iter().map(|d| forecast(d, scale, l))));
    div().w_full().opacity(shown).mt(px((1.0 - shown) * 8.0))
        .child(frame::shell(l).overflow_hidden().p(px(12.0)).text_color(l.ink).font_features(frame::tabular())
            .bg(linear_gradient(155.0, linear_color_stop(l.hue.opacity(0.09), 0.0), linear_color_stop(l.ink.opacity(0.025), 1.0)))
            .child(location).child(current).children(days)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Forecast, extent, symbol};

    #[test]
    fn weather_scale_ignores_partial_days_and_constant_ranges() {
        let day = |min, max| Forecast { day: "A".into(), condition: None, icon: None, min, max };
        assert_eq!(extent(&[]), None);
        assert_eq!(extent(&[day(Some(0.0), Some(0.0))]), None);
        assert_eq!(extent(&[day(None, Some(40.0)), day(Some(-5.0), Some(0.0)), day(Some(-1.0), Some(10.0))]), Some((-5.0, 10.0)));
    }

    #[test]
    fn weather_icons_are_local_and_drawable() {
        for key in ["sun", "moon", "partly_cloudy", "cloud", "rain", "storm", "snow", "fog", "wind"] {
            let art = symbol(key).unwrap();
            resvg::usvg::Tree::from_str(art, &resvg::usvg::Options::default()).unwrap();
        }
        assert_eq!(symbol("Lluvia"), symbol("rain"));
        assert!(symbol("https://example.org/rain.svg").is_none());
    }
}
