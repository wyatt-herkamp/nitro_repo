use http::HeaderValue;
use jiff::{Timestamp, fmt::rfc2822};

use crate::utils::bad_request::BadRequestErrors;

pub fn date_time_for_header(date_time: &Timestamp) -> HeaderValue {
    let date_time = rfc2822::DateTimePrinter::new()
        .timestamp_to_rfc9110_string(date_time)
        .expect("Failed to format date time for header");
    HeaderValue::from_str(date_time.as_str()).expect("Failed to convert date time to header")
}
pub fn parse_date_time(header_value: &HeaderValue) -> Result<Timestamp, BadRequestErrors> {
    let date_time = header_value.to_str()?;
    rfc2822::DateTimeParser::new()
        .parse_timestamp(date_time)
        .map_err(BadRequestErrors::from)
}

#[cfg(test)]
mod tests {
    use http::HeaderValue;

    #[test]
    fn http_date_round_trip() {
        let time: jiff::Timestamp = "1994-11-06T08:49:37Z".parse().unwrap();
        let header = super::date_time_for_header(&time);
        assert_eq!(header, "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(super::parse_date_time(&header).unwrap(), time);
        let with_offset = HeaderValue::from_static("Sun, 06 Nov 1994 03:49:37 -0500");
        assert_eq!(super::parse_date_time(&with_offset).unwrap(), time);
    }
}
