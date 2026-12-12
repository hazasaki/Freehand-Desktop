//! Layout and replay timeline for the native drawer. The browser paints these primitives.
use crate::{Task, board::handle};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn scene(tasks: &[Task], feed: &[Value]) -> Value {
    let mut ids = vec!["@coordinator".to_owned()];
    ids.extend(tasks.iter().map(|t| handle(&t.name)));
    if feed.iter().any(|p| p["to"] == "@all") {
        ids.push("@all".into());
    }
    // The scheduler bounds this to 128 workers plus the two logical nodes.
    let size = f64::from(u16::try_from(ids.len()).expect("bounded roster"));
    let height = if size > 6. {
        size.div_euclid(3.).mul_add(85., 120.)
    } else {
        380.
    };
    let mut points = BTreeMap::new();
    let mut nodes = Vec::new();
    for (i, id) in (0_u16..).zip(&ids) {
        let angle = std::f64::consts::TAU * f64::from(i) / size - std::f64::consts::FRAC_PI_2;
        let x = 320. + 205. * angle.cos();
        let y = height / 2. + (height / 2. - 40.) * angle.sin();
        // A large circular orbit would overlap at the poles. Give each label its own grid cell.
        let (x, y) = if size > 6. {
            (105. + 215. * f64::from(i % 3), 50. + 85. * f64::from(i / 3))
        } else {
            (x, y)
        };
        points.insert(id.as_str(), (x, y));
        let short = id.replace("@freehand-", "@");
        let label = if short.len() > 18 {
            format!("{}…", &short[..17])
        } else {
            short
        };
        nodes.push(json!({"id":id,"label":label,"x":x,"y":y}));
    }
    let mut mentions = BTreeMap::<(&str, &str), Vec<usize>>::new();
    for (i, p) in feed.iter().enumerate() {
        if let (Some(a), Some(b)) = (p["from"].as_str(), p["to"].as_str()) {
            mentions.entry((a, b)).or_default().push(i + 1);
        }
    }
    let mut edges = Vec::new();
    for ((source, target), steps) in mentions {
        let (Some(&(start_x, start_y)), Some(&(end_x, end_y))) =
            (points.get(source), points.get(target))
        else {
            continue;
        };
        let curve = if source == target {
            format!("M{},{} q-25,-32 44,0", start_x - 22., start_y - 17.)
        } else {
            let len = (end_x - start_x).hypot(end_y - start_y);
            let (dx, dy) = ((end_x - start_x) / len, (end_y - start_y) / len);
            let pad = 1. / (dx.abs() / 76.).max(dy.abs() / 17.);
            format!(
                "M{},{} Q{},{} {},{}",
                start_x + dx * pad,
                start_y + dy * pad,
                start_x.midpoint(end_x) - dy * 35.,
                start_y.midpoint(end_y) + dx * 35.,
                end_x - dx * pad,
                end_y - dy * pad
            )
        };
        edges.push(json!({"from":source,"to":target,"path":curve,"steps":steps}));
    }
    json!({"nodes":nodes,"edges":edges,"height":height})
}
