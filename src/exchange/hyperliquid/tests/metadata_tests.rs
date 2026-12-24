use crate::exchange::hyperliquid::*;


#[test]
    fn test_deserialize_perp_metadata() {
      let json = r#"
      {
          "universe": [
              {
                  "name": "BTC",
                  "szDecimals": 5
              },
              {
                  "name": "ETH",
                  "szDecimals": 4
              }
          ]
      }
      "#;

      let metadata: PerpMetaResponse = 
        serde_json::from_str(json).unwrap();

      assert_eq!(metadata.universe.len(), 2);
      assert_eq!(metadata.universe[0].name, "BTC");
      assert_eq!(metadata.universe[0].sz_decimals, 5);
    }

#[test]
    fn test_find_perp_asset() {
      let metadata = PerpMetaResponse {
          universe: vec![
              PerpAsset {
                  name: "BTC".to_string(),
                  sz_decimals: 5,
              },
              PerpAsset {
                  name: "ETH".to_string(),
                  sz_decimals: 4,
              },
          ],
      };

      let btc = find_perp_asset(&metadata, "BTC");

      assert!(btc.is_some());
      assert_eq!(btc.unwrap().sz_decimals, 5);

      let sol = find_perp_asset(&metadata, "SOL");

      assert!(sol.is_none());
    }

#[test]
    fn test_get_perp_precision() {
      let btc = PerpAsset {
          name: "BTC".to_string(),
          sz_decimals: 5,
      };

      let precision = get_perp_precision(&btc).unwrap();

      assert_eq!(
          precision,
          PerpPrecision {
              price_decimals: 1,
              quantity_decimals: 5,
          }
      );
    }

#[test]
    fn test_get_btc_precision_from_metadata() {
      let metadata = PerpMetaResponse {
          universe: vec![
              PerpAsset {
                  name: "BTC".to_string(),
                  sz_decimals: 5,
              },
              PerpAsset {
                  name: "ETH".to_string(),
                  sz_decimals: 4,
              },
          ],
      };

      let btc = find_perp_asset(&metadata, "BTC").unwrap();

      let precision = get_perp_precision(btc).unwrap();

      assert_eq!(precision.price_decimals, 1);
      assert_eq!(precision.quantity_decimals, 5);
    }
