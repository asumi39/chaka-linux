//! 4-tier HTTPS latency grading shared across all Chaka clients.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyGrade {
    Positive,
    Warning,
    Slow,
    Danger,
}

pub fn grade(ms: i32) -> LatencyGrade {
    if ms < 0 || ms >= 1200 {
        LatencyGrade::Danger
    } else if ms < 300 {
        LatencyGrade::Positive
    } else if ms < 700 {
        LatencyGrade::Warning
    } else {
        LatencyGrade::Slow
    }
}

#[allow(dead_code)]
pub fn css_class(ms: i32) -> &'static str {
    match grade(ms) {
        LatencyGrade::Positive => "latency-positive",
        LatencyGrade::Warning => "latency-warning",
        LatencyGrade::Slow => "latency-slow",
        LatencyGrade::Danger => "latency-danger",
    }
}

#[allow(dead_code)]
pub fn hex_color(ms: i32) -> &'static str {
    match grade(ms) {
        LatencyGrade::Positive => "#3ECF8E",
        LatencyGrade::Warning => "#F0B429",
        LatencyGrade::Slow => "#F0883E",
        LatencyGrade::Danger => "#EF7A82",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_four_tier_https_scale() {
        assert_eq!(grade(-1), LatencyGrade::Danger);
        assert_eq!(grade(0), LatencyGrade::Positive);
        assert_eq!(grade(299), LatencyGrade::Positive);
        assert_eq!(grade(300), LatencyGrade::Warning);
        assert_eq!(grade(699), LatencyGrade::Warning);
        assert_eq!(grade(700), LatencyGrade::Slow);
        assert_eq!(grade(1199), LatencyGrade::Slow);
        assert_eq!(grade(1200), LatencyGrade::Danger);
    }
}
