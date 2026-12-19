//! Worker messages. Progress is per media stream. Do not infer a size or ETA
//! when the remote server or yt-dlp did not return it.
use crate::model::size;
#[derive(Debug, Clone)]
pub enum Update {
    Title(String),
    Status(String),
    Bytes(Transfer),
}
#[derive(Debug, Clone, Default)]
pub struct Transfer {
    pub bytes: u64,
    pub total: Option<u64>,
    pub estimated: bool,
    pub speed: Option<f64>,
    pub eta: Option<u64>,
    pub stream: &'static str,
}
fn number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.)
}
impl Transfer {
    pub fn direct(bytes: u64, total: u64, seconds: f64) -> Self {
        let speed = (bytes as f64 / seconds.max(0.001)).max(1.);
        Self {
            bytes,
            total: (total > 0).then_some(total),
            estimated: false,
            speed: Some(speed),
            eta: (total > bytes).then(|| ((total - bytes) as f64 / speed).ceil() as u64),
            stream: "Baixando",
        }
    }
    pub fn ratio(&self) -> Option<f32> {
        self.total
            .filter(|&t| t > 0)
            .map(|t| (self.bytes as f64 / t as f64).min(1.) as f32)
    }
    pub fn detail(&self) -> String {
        let mut items = vec![self.stream.to_string()];
        if let Some(t) = self.total {
            items.push(format!(
                "{} de {}{}",
                size(self.bytes as i64),
                if self.estimated { "≈ " } else { "" },
                size(t as i64)
            ));
        } else if self.bytes > 0 {
            items.push(size(self.bytes as i64))
        }
        if let Some(s) = self.speed.filter(|v| *v > 0.) {
            items.push(format!("{}/s", size(s as i64)))
        }
        if let Some(t) = self.eta.filter(|&t| t > 0 && t < 864000) {
            let remaining = if t >= 3600 {
                format!("{} h {:02} min", t / 3600, t / 60 % 60)
            } else if t >= 60 {
                format!("{} min {:02} s", t / 60, t % 60)
            } else {
                format!("{t} s")
            };
            items.push(format!(
                "{remaining} {}",
                if t == 1 { "restante" } else { "restantes" }
            ));
        }
        items.join("   ·   ")
    }
}
pub fn parse(line: &str) -> Option<Update> {
    if let Some(value) = line.strip_prefix("ORBIT_TITLE:") {
        let title = serde_json::from_str::<String>(value).ok()?;
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        return (!title.is_empty() && title != "NA")
            .then(|| Update::Title(title.chars().take(240).collect()));
    }
    if line.starts_with("ORBIT_PROCESS")
        || line.starts_with("[Merger]")
        || line.starts_with("[ExtractAudio]")
    {
        return Some(Update::Status("Finalizando…".into()));
    }
    let mut data = line
        .strip_prefix("ORBIT_PROGRESS:")?
        .split('|')
        .map(str::trim);
    let state = data.next()?;
    if state == "finished" {
        return Some(Update::Status("Finalizando…".into()));
    }
    if state != "downloading" {
        return None;
    }
    let bytes = number(data.next()?)? as u64;
    let exact = number(data.next()?).filter(|v| *v >= 1.);
    let estimate = number(data.next()?).filter(|v| *v >= 1.);
    let speed = number(data.next()?).filter(|v| *v > 0.);
    let eta = number(data.next()?).map(|v| v as u64);
    let stream = match (data.next(), data.next()) {
        (Some("none"), _) => "Baixando áudio",
        (_, Some("none")) => "Baixando vídeo",
        _ => "Baixando",
    };
    Some(Update::Bytes(Transfer {
        bytes,
        total: exact.or(estimate).map(|v| v as u64),
        estimated: exact.is_none() && estimate.is_some(),
        speed,
        eta,
        stream,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_progress() {
        let Some(Update::Bytes(v)) =
            parse("ORBIT_PROGRESS:downloading|2048|4096|4800|1024.0|2|none|opus")
        else {
            panic!()
        };
        assert_eq!(v.ratio(), Some(0.5));
        let s = v.detail();
        for x in ["áudio", "KB/s", "2 s"] {
            assert!(s.contains(x))
        }
        assert!(!v.estimated);
        let Some(Update::Bytes(v)) = parse("ORBIT_PROGRESS:downloading|100|NA|200|NA|NA|h264|none")
        else {
            panic!()
        };
        assert_eq!(v.ratio(), Some(0.5));
        assert!(v.estimated);
        assert!(parse("[download] 50% from a title").is_none());
        assert!(parse("ORBIT_PROGRESS:downloading|NaN|2|NA|0|1").is_none());
        let Some(Update::Title(t)) = parse(r#"ORBIT_TITLE:"Música \n ao vivo""#) else {
            panic!()
        };
        assert_eq!(t, "Música ao vivo");
    }
    #[test]
    fn unknown_length_and_direct_eta() {
        assert_eq!(Transfer::direct(15, 0, 0.2).ratio(), None);
        let p = Transfer::direct(10, 50, 2.);
        assert_eq!(p.eta, Some(8));
        assert_eq!(p.speed, Some(5.));
        assert_eq!(p.ratio(), Some(0.2));
    }
}
