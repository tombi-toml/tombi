use rstest::rstest;
use tombi_date_time::OffsetDateTime;

#[rstest]
#[case::epoch("1970-01-01T00:00:00Z", 0)]
#[case::fraction("1970-01-01T00:00:00.000000001Z", 1)]
#[case::before_epoch("1969-12-31T23:59:59.5Z", -500_000_000)]
#[case::positive_offset("1970-01-01T09:00:00+09:00", 0)]
#[case::negative_offset("1969-12-31T23:30:00-00:30", 0)]
#[case::leap_day("2024-02-29T00:00:00Z", 1_709_164_800_000_000_000)]
#[case::after_leap_day("2024-03-01T00:00:00Z", 1_709_251_200_000_000_000)]
#[case::min("0000-01-01T00:00:00Z", -62_167_219_200_000_000_000)]
#[case::max("9999-12-31T23:59:59Z", 253_402_300_799_000_000_000)]
fn unix_timestamp_nanos(#[case] input: &str, #[case] expected: i128) {
    let date_time = input.parse::<OffsetDateTime>().unwrap();
    pretty_assertions::assert_eq!(date_time.unix_timestamp_nanos(), expected);
}
