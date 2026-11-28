pub mod iso_8601 {
    use jiff::Timestamp;
    use serde::{Deserialize, Serialize};

    pub fn serialize<S>(time: &Timestamp, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        to_string(time).serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Timestamp, D::Error>
    where
        D: serde::de::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        from_string(&s).map_err(serde::de::Error::custom)
    }
    pub fn to_string(time: &Timestamp) -> String {
        time.to_string()
    }
    pub fn from_string(s: &str) -> Result<Timestamp, jiff::Error> {
        s.parse()
    }

    #[cfg(test)]
    mod tests {
        #[test]
        pub fn test() {
            let from = super::from_string("2024-08-28T00:09:11.230Z").unwrap();
            assert_eq!(super::to_string(&from), "2024-08-28T00:09:11.23Z");
        }
    }
}
