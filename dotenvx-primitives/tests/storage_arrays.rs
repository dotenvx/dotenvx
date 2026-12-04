use dotenvx_primitives::{storagecheck, storagepolicy};
use std::collections::HashMap;
#[test]
fn checks_every_value_and_preserves_arrays() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/storage-arrays.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let policy = storagepolicy(case["source"].as_str().unwrap(), None).unwrap();
        let values: HashMap<String, Vec<String>> =
            serde_json::from_value(case["values"].clone()).unwrap();
        let result = storagecheck(&policy, &values);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(serde_json::to_value(codes).unwrap(), case["codes"]);
        assert!(result.errors.iter().all(|e| e.strict));
        assert_eq!(result.checked, values);
    }
}
