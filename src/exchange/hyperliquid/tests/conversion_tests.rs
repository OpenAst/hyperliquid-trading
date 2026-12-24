use crate::exchange::hyperliquid::*;
fn test_precision() -> PerpPrecision {
    PerpPrecision { price_decimals: 3, quantity_decimals: 3 }
}

#[test]
    fn test_parse_scaled_decimal() {
      let cases = [
        ("47215.25", 3, 47_215_250),
        ("2.5", 3, 2_500),
        ("10", 3, 10_000),
        ("10.125", 3, 10_125),
        ("10.25", 2, 1_025),
      ];

      for (input, decimals, expected) in cases {
        assert_eq!(
          parse_scaled_decimal(input, decimals).unwrap(),
          expected
        );
      }
    }

#[test]
    fn test_parse_scaled_decimal_rejects_excess_precision() {
      let result = parse_scaled_decimal("10.1234", 3);

      assert_eq!(
        result,
        Err(DecimalConversionError::TooManyDecimalPlaces {
          allowed: 3,
          received: 4,
        })
      );
    }

#[test]
    fn test_parse_scaled_decimal_rejects_invalid_input() {
      assert_eq!(
        parse_scaled_decimal("abc", 3),
        Err(DecimalConversionError::InvalidFormat)
      );

      assert_eq!(
        parse_scaled_decimal("", 3),
        Err(DecimalConversionError::EmptyInput)
      );
    }

#[test]
    fn test_parse_scaled_decimal_detects_overflow() {
      assert_eq!(
          parse_scaled_decimal("18446744073709551615", 1),
          Err(DecimalConversionError::Overflow)
      );
    }

#[test]
    fn test_parse_scaled_decimal_small_fraction() {
      assert_eq!(
          parse_scaled_decimal("0.001", 3),
          Ok(1)
      );
    }

#[test]
    fn test_parse_scaled_decimal_rejects_trailing_decimal_point() {
      assert_eq!(
          parse_scaled_decimal("10.", 3),
          Err(DecimalConversionError::InvalidFormat)
      );
    }

#[test]
    fn test_parse_scaled_decimal_zero_precision() {
      assert_eq!(
          parse_scaled_decimal("10", 0),
          Ok(10)
      );
    }

#[test]
    fn test_convert_l2_book_to_market_snapshot() {
      let json = r#"{
          "coin": "BTC",
          "time": 1754450974231,
          "levels": [
              [
                  {"px": "90000", "sz": "2.5", "n": 3},
                  {"px": "89990", "sz": "1.2", "n": 2}
              ],
              [
                  {"px": "90010", "sz": "1.8", "n": 2},
                  {"px": "90020", "sz": "3.1", "n": 4}
              ]
          ]
      }"#;

      let book: L2BookResponse = serde_json::from_str(json).unwrap();
      let precision = test_precision();
      let snapshot = book.to_market_snapshot(&precision).unwrap();

      assert_eq!(snapshot.coin, "BTC");
      assert_eq!(snapshot.timestamp, 1754450974231);

      assert_eq!(snapshot.bids.len(), 2);
      assert_eq!(snapshot.asks.len(), 2);

      assert_eq!(snapshot.bids[0].price, 90_000_000);
      assert_eq!(snapshot.bids[0].quantity, 2_500);

      assert_eq!(snapshot.asks[0].price, 90_010_000);
      assert_eq!(snapshot.asks[0].quantity, 1_800);
    }

#[test]
    fn test_snapshot_rejects_missing_bids() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![],
      };
      let precision = test_precision();

      assert_eq!(
          book.to_market_snapshot(&precision).unwrap_err(),
          DecimalConversionError::InvalidBookStructure
      );
    }

#[test]
    fn test_snapshot_rejects_missing_asks() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![
              vec![],
          ],
      };

      let precision = test_precision();

      assert_eq!(
        book.to_market_snapshot(&precision).unwrap_err(),
        DecimalConversionError::InvalidBookStructure
      );
    }

#[test]
    fn test_snapshot_rejects_extra_book_side() {
      let book = L2BookResponse {
          coin: "BTC".to_string(),
          time: 12345,
          levels: vec![
              vec![],
              vec![],
              vec![],
          ],
      };

     let precision = test_precision();

      assert_eq!(
        book.to_market_snapshot(&precision).unwrap_err(),
        DecimalConversionError::InvalidBookStructure
      );
    }
