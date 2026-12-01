use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::models::{
    ActiveTopping, BillItem, BillStatus, BillsDocument, DataBucket, DataBucketKind, MoneyValue,
    PlanUsage, PovoWebPage, PovoWebPageKind, ProfileWebInfo, PurchaseRecord, PurchasedProduct,
    ToppingOrderResult, ToppingProduct, ToppingSection,
};

fn parse_json_obj(raw: &str) -> Option<Map<String, Value>> {
    serde_json::from_str::<Value>(raw).ok()?.as_object().cloned()
}

fn unwrap_obj<'a>(
    root: &'a Map<String, Value>,
    stop_at: &[&str],
    max_depth: usize,
) -> Option<&'a Map<String, Value>> {
    let mut current = root;
    for _ in 0..max_depth {
        if stop_at.iter().any(|k| current.contains_key(*k)) {
            return Some(current);
        }
        let next = current
            .get("result")
            .or_else(|| current.get("data"))
            .and_then(|v| v.as_object())?;
        current = next;
    }
    Some(current)
}

fn get_obj<'a>(parent: Option<&'a Map<String, Value>>, names: &[&str]) -> Option<&'a Map<String, Value>> {
    let parent = parent?;
    for name in names {
        if let Some(obj) = parent.get(*name).and_then(|v| v.as_object()) {
            return Some(obj);
        }
    }
    None
}

fn get_array<'a>(parent: Option<&'a Map<String, Value>>, names: &[&str]) -> Option<&'a Vec<Value>> {
    let parent = parent?;
    for name in names {
        if let Some(arr) = parent.get(*name).and_then(|v| v.as_array()) {
            return Some(arr);
        }
    }
    None
}

fn get_str(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<String> {
    let parent = parent?;
    for name in names {
        if let Some(s) = parent.get(*name).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn get_raw_str(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<String> {
    let parent = parent?;
    for name in names {
        if let Some(s) = parent.get(*name).and_then(|v| v.as_str()) {
            if !s.trim().is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn get_f64(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<f64> {
    let parent = parent?;
    for name in names {
        if let Some(val) = parent.get(*name) {
            if let Some(num) = val.as_f64() {
                return Some(num);
            }
            if let Some(s) = val.as_str() {
                if let Ok(parsed) = s.trim().parse::<f64>() {
                    return Some(parsed);
                }
            }
        }
    }
    None
}

fn get_i64(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<i64> {
    let parent = parent?;
    for name in names {
        if let Some(val) = parent.get(*name) {
            if let Some(num) = val.as_i64() {
                return Some(num);
            }
            if let Some(num) = val.as_f64() {
                return Some(num as i64);
            }
            if let Some(s) = val.as_str() {
                if let Ok(parsed) = s.trim().parse::<i64>() {
                    return Some(parsed);
                }
            }
        }
    }
    None
}

fn get_bool(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<bool> {
    let parent = parent?;
    for name in names {
        if let Some(val) = parent.get(*name) {
            if let Some(b) = val.as_bool() {
                return Some(b);
            }
            if let Some(s) = val.as_str() {
                if s.eq_ignore_ascii_case("true") {
                    return Some(true);
                }
                if s.eq_ignore_ascii_case("false") {
                    return Some(false);
                }
            }
        }
    }
    None
}

fn get_epoch_millis(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<i64> {
    let raw = get_i64(parent, names)?;
    Some(if raw > 100_000_000_000 {
        raw
    } else {
        raw * 1000
    })
}

pub fn format_money(value: f64, prefix: Option<&str>, postfix: Option<&str>) -> String {
    let rounded = value.round() as i64;
    let num_str = if (value - rounded as f64).abs() < 0.005 {
        format_with_commas(rounded)
    } else {
        let s = format!("{:.2}", value);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };

    if let Some(symbol) = prefix.map(str::trim).filter(|s| !s.is_empty()) {
        if matches!(symbol, "円" | "圓" | "JPY" | "yen") {
            return format!("{}{}", num_str, symbol);
        }
        return format!("{}{}", symbol, num_str);
    }

    if let Some(post) = postfix
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "JPY")
    {
        return format!("{}{}", num_str, post);
    }

    format!("{}円", num_str)
}

fn format_with_commas(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let digits = n.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let rev: String = out.chars().rev().collect();
    format!("{}{}", sign, rev)
}

fn get_money(parent: Option<&Map<String, Value>>, names: &[&str]) -> Option<MoneyValue> {
    let node = get_obj(parent, names)?;
    let value = get_f64(Some(node), &["value", "amount"])?;
    let prefix = get_str(Some(node), &["prefix"]);
    let postfix = get_str(Some(node), &["postfix"]);
    let discount = get_f64(Some(node), &["discount"]);
    let formatted = format_money(value, prefix.as_deref(), postfix.as_deref());
    Some(MoneyValue {
        value,
        prefix,
        postfix,
        discount,
        formatted,
    })
}

pub fn parse_plan_usage(raw: &str) -> Option<PlanUsage> {
    let root = parse_json_obj(raw)?;
    let stop_keys: Vec<&str> = DataBucketKind::all().iter().map(|k| k.json_key()).collect();
    let data = unwrap_obj(&root, &stop_keys, 3)?;

    let mut buckets = Vec::new();
    for kind in DataBucketKind::all() {
        if let Some(node) = data.get(kind.json_key()).and_then(|v| v.as_object()) {
            let used_kb = get_f64(Some(node), &["used", "used_kb"]).unwrap_or(0.0);
            let left_kb = get_f64(Some(node), &["left", "remaining"]).unwrap_or(0.0);
            let plan_kb = get_f64(Some(node), &["plan_kb"]);
            let section = get_str(Some(node), &["section"]);
            let unit = get_str(Some(node), &["unit", "unit_type"]);
            let section_min_value_kb = get_f64(Some(node), &["section_min_value"]);
            buckets.push(DataBucket {
                kind,
                label: kind.label().to_string(),
                used_kb,
                left_kb,
                plan_kb,
                section,
                unit,
                section_min_value_kb,
            });
        }
    }

    if buckets.is_empty() {
        return None;
    }

    let total_left_kb = buckets.iter().map(|b| b.left_kb).sum();
    let total_used_kb = buckets.iter().map(|b| b.used_kb).sum();
    let promotion = get_obj(Some(data), &["promotion_text"]);
    Some(PlanUsage {
        buckets,
        total_left_kb,
        total_used_kb,
        promotion_line1: get_str(promotion, &["line1"]),
        promotion_line2: get_str(promotion, &["line2"]),
    })
}

fn component_objects(raw: &str) -> Vec<Map<String, Value>> {
    let Some(root) = parse_json_obj(raw) else {
        return Vec::new();
    };
    let Some(widgets) = get_array(Some(&root), &["widgets", "pageWidgets"]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for w in widgets {
        if let Some(w_obj) = w.as_object() {
            if let Some(comps) = get_array(Some(w_obj), &["components", "items"]) {
                for c in comps {
                    if let Some(c_obj) = c.as_object() {
                        out.push(c_obj.clone());
                    }
                }
            }
        }
    }
    out
}

pub fn parse_active_toppings(raw: &str) -> Vec<ActiveTopping> {
    let mut section: Option<String> = None;
    let mut toppings = Vec::new();

    for comp in component_objects(raw) {
        let Some(tile_type) = get_str(Some(&comp), &["type"]) else {
            continue;
        };
        let data = get_obj(Some(&comp), &["data"]).unwrap_or(&comp);

        if tile_type.ends_with("plan-header") {
            section = get_str(Some(data), &["title"]);
        } else if tile_type.ends_with("plan-detail") {
            let name = get_str(get_obj(Some(data), &["name"]), &["title"])
                .or_else(|| get_str(Some(data), &["title"]));
            let Some(name) = name else { continue };
            let remaining = get_str(get_obj(Some(data), &["remaining"]), &["value"]);
            let expiry = get_raw_str(get_obj(Some(data), &["expiry"]), &["value"]);
            let mut lines = expiry
                .as_deref()
                .map(|s| {
                    s.lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let expiry_date = if !lines.is_empty() {
                Some(lines.remove(0))
            } else {
                None
            };
            let expiry_remaining = lines.into_iter().next();

            toppings.push(ActiveTopping {
                section: section.clone(),
                name,
                remaining,
                expiry,
                expiry_date,
                expiry_remaining,
            });
        }
    }
    toppings
}

pub fn parse_purchases(raw: &str) -> Vec<PurchaseRecord> {
    let mut records = Vec::new();
    for comp in component_objects(raw) {
        let Some(tile_type) = get_str(Some(&comp), &["type"]) else {
            continue;
        };
        if !tile_type.contains("status-card") {
            continue;
        }
        let data = get_obj(Some(&comp), &["data"]).unwrap_or(&comp);
        let order_id = get_str(Some(data), &["order_id", "orderId"]);
        let status = get_str(Some(data), &["status"]);
        let order_status = get_str(Some(data), &["order_status", "orderStatus"]);
        let purchase_date = get_str(Some(data), &["purchase_date", "order_date", "date"]);
        let products = get_array(Some(data), &["products"])
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_object())
                    .map(|p| PurchasedProduct {
                        name: get_str(Some(p), &["product_name", "name", "title"]),
                        price: get_str(Some(p), &["price"]),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let succeeded = order_status
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("success"))
            .unwrap_or(false);
        records.push(PurchaseRecord {
            order_id,
            status,
            order_status,
            purchase_date,
            products,
            succeeded,
        });
    }
    records
}

pub fn parse_profile_web(raw: &str) -> ProfileWebInfo {
    let comps = component_objects(raw);
    let payment_masked = comps
        .iter()
        .find(|c| get_str(Some(c), &["type"]).as_deref() == Some("tile-credit-card"))
        .and_then(|c| {
            let data = get_obj(Some(c), &["data"]).unwrap_or(c);
            get_str(Some(data), &["description"])
        });

    let mut seen_kinds = HashSet::new();
    let mut web_pages = Vec::new();

    for comp in &comps {
        let Some(action) = get_obj(Some(comp), &["action"]) else {
            continue;
        };
        if get_str(Some(action), &["type"]).as_deref() != Some("web_view") {
            continue;
        }
        let Some(web_view) =
            get_obj(Some(action), &["data"]).and_then(|d| get_obj(Some(d), &["web_view", "webView"]))
        else {
            continue;
        };
        let Some(link) = get_str(Some(web_view), &["link", "url"]) else {
            continue;
        };
        let Some(kind) = PovoWebPageKind::of_link(&link) else {
            continue;
        };
        let key = format!("{:?}", kind);
        if !seen_kinds.insert(key) {
            continue;
        }
        web_pages.push(PovoWebPage {
            kind,
            link,
            exit_url: get_str(Some(web_view), &["exit_url", "exitUrl"]),
            needs_xauth: get_bool(Some(web_view), &["needs_xauth", "needsXauth"]).unwrap_or(false),
        });
    }

    ProfileWebInfo {
        payment_masked,
        web_pages,
    }
}

pub fn parse_catalogue(raw: &str) -> Vec<ToppingSection> {
    let mut sections = Vec::new();
    for comp in component_objects(raw) {
        if get_str(Some(&comp), &["type"]).as_deref() != Some("addon-section") {
            continue;
        }
        let Some(data) = get_obj(Some(&comp), &["data"]) else {
            continue;
        };
        let products: Vec<ToppingProduct> = get_array(Some(data), &["items"])
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_object())
                    .filter_map(parse_catalogue_product)
                    .collect()
            })
            .unwrap_or_default();
        if products.is_empty() {
            continue;
        }
        let title = get_str(get_obj(Some(data), &["sectionHeader"]), &["title"]);
        sections.push(ToppingSection { title, products });
    }
    sections
}

fn parse_catalogue_product(item: &Map<String, Value>) -> Option<ToppingProduct> {
    let tile = get_obj(Some(item), &["data"]);
    let popup = get_obj(Some(item), &["action"])
        .and_then(|a| get_obj(Some(a), &["data"]))
        .and_then(|d| get_obj(Some(d), &["product_popup", "productPopup"]));

    let id = get_str(popup, &["id"]).or_else(|| get_str(tile, &["id"]))?;
    let name = get_str(popup, &["title"])
        .or_else(|| get_str(get_obj(tile, &["name"]), &["title"]))?;
    let validity = get_str(get_obj(tile, &["validity"]), &["title"]);
    let price = get_str(popup, &["price"])
        .or_else(|| get_str(get_obj(tile, &["price"]), &["title"]));
    let requires_3ds = get_bool(popup, &["is_3ds_topping", "is3dsTopping"]).unwrap_or(false);

    Some(ToppingProduct {
        id,
        name,
        validity,
        price,
        requires_3ds,
    })
}

#[allow(dead_code)]
pub fn parse_order_result(raw: &str) -> Option<ToppingOrderResult> {
    let root = parse_json_obj(raw)?;
    let result = get_obj(Some(&root), &["result"]).unwrap_or(&root);
    Some(ToppingOrderResult {
        challenge_url: get_str(Some(result), &["challenge_url", "challengeUrl"]),
        order_ref: get_str(Some(result), &["order_ref", "orderRef", "order_id", "orderId"]),
        payment_ref: get_str(Some(result), &["p_ref", "pRef"]),
    })
}

pub fn parse_bills_document(raw: &str) -> Option<BillsDocument> {
    let root_obj = parse_json_obj(raw)?;
    let root = unwrap_obj(
        &root_obj,
        &["past_bills", "upcoming_bill", "instant_charges"],
        3,
    )?;

    let past_obj = get_obj(Some(root), &["past_bills"]);
    let upcoming_obj = get_obj(Some(root), &["upcoming_bill"]);
    let instant_obj = get_obj(Some(root), &["instant_charges"]);

    if past_obj.is_none() && upcoming_obj.is_none() && instant_obj.is_none() {
        return None;
    }

    let past = get_array(past_obj, &["list"])
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_object())
                .map(parse_past_bill)
                .collect()
        })
        .unwrap_or_default();

    let upcoming = get_array(upcoming_obj, &["list"])
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_object())
                .map(parse_upcoming_bill)
                .collect()
        })
        .unwrap_or_default();

    let instant_charges = get_array(instant_obj, &["list"])
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_object())
                .map(parse_instant_charge)
                .collect()
        })
        .unwrap_or_default();

    Some(BillsDocument {
        past,
        upcoming,
        instant_charges,
        instant_charges_paid: get_money(instant_obj, &["paid"]),
        upcoming_total: get_money(upcoming_obj, &["total"]),
    })
}

fn has_pdf_action(node: &Map<String, Value>) -> bool {
    get_array(Some(node), &["actions"])
        .map(|arr| {
            arr.iter().any(|a| {
                a.as_object()
                    .and_then(|o| o.get("type"))
                    .and_then(|t| t.as_str())
                    == Some("pdf")
            })
        })
        .unwrap_or(false)
}

fn parse_past_bill(node: &Map<String, Value>) -> BillItem {
    let status = match get_str(Some(node), &["type"])
        .as_deref()
        .map(|s| s.to_ascii_uppercase())
        .as_deref()
    {
        Some("PAID") => BillStatus::Paid,
        None => BillStatus::Unknown,
        Some(_) => BillStatus::Unpaid,
    };
    BillItem {
        bill_id: get_str(Some(node), &["billId", "bill_id"]),
        title: get_str(Some(node), &["title"]),
        subtitle: get_str(Some(node), &["subtitle", "subtitleSuffix", "subtitle_suffix"]),
        status,
        amount: get_money(Some(node), &["total", "amount", "price"]),
        time_epoch_millis: get_epoch_millis(Some(node), &["time", "date"]),
        has_pdf: has_pdf_action(node),
    }
}

fn parse_upcoming_bill(node: &Map<String, Value>) -> BillItem {
    BillItem {
        bill_id: None,
        title: get_str(Some(node), &["label", "title"]),
        subtitle: get_str(Some(node), &["subtitle"]),
        status: BillStatus::Upcoming,
        amount: get_money(Some(node), &["amount", "total", "price"]),
        time_epoch_millis: get_epoch_millis(Some(node), &["time", "date"]),
        has_pdf: false,
    }
}

fn parse_instant_charge(node: &Map<String, Value>) -> BillItem {
    BillItem {
        bill_id: get_str(Some(node), &["billId", "bill_id", "id"]),
        title: get_str(Some(node), &["title", "label", "name"]),
        subtitle: get_str(Some(node), &["subtitle", "description"]),
        status: BillStatus::Instant,
        amount: get_money(Some(node), &["price", "paid", "amount", "total"]),
        time_epoch_millis: get_epoch_millis(Some(node), &["date", "time", "created_at"]),
        has_pdf: false,
    }
}

pub fn parse_referral_code(raw: &str) -> Option<String> {
    let root = parse_json_obj(raw)?;
    let unwrapped = unwrap_obj(&root, &["referral_code", "referralCode", "code"], 3)?;
    get_str(Some(unwrapped), &["referral_code", "referralCode", "code"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{calculate_suspension_forecast, expiry_from_purchase_date};
    use chrono::NaiveDate;

    #[test]
    fn parse_usage_fractional_kb_and_buckets() {
        let raw = r#"{
            "data": {
                "basic": { "used": 0, "left": 0, "plan_kb": 0 },
                "boost": { "used": 1024.5, "left": 58147676.87109375, "section": "データ" },
                "bonus": { "used": 100.25, "left": 2048.0 },
                "promotion_text": { "line1": "データ残量あり", "line2": "" }
            }
        }"#;
        let usage = parse_plan_usage(raw).expect("plan usage");
        assert_eq!(usage.buckets.len(), 3);
        let boost = usage
            .buckets
            .iter()
            .find(|b| b.kind == DataBucketKind::Boost)
            .unwrap();
        assert!((boost.left_kb - 58147676.87109375).abs() < 1e-6);
        assert!(boost.plan_kb.is_none());
        assert_eq!(usage.promotion_line1.as_deref(), Some("データ残量あり"));
        assert!(usage.promotion_line2.is_none());
    }

    #[test]
    fn parse_usage_unknown_shape_returns_none() {
        assert!(parse_plan_usage(r#"{"status":"ok","foo":"bar"}"#).is_none());
    }

    #[test]
    fn parse_catalogue_handles_empty_strings_and_popup_priority() {
        let raw = r#"{
            "widgets": [{
                "components": [
                    {
                        "type": "addon-section",
                        "data": {
                            "sectionHeader": { "title": "データトッピング" },
                            "items": [
                                {
                                    "data": {
                                        "id": "SKU_TILE",
                                        "name": { "title": "" },
                                        "validity": { "title": "30日間" },
                                        "price": { "title": "990円" }
                                    },
                                    "action": {
                                        "data": {
                                            "product_popup": {
                                                "id": "SKU_POPUP",
                                                "title": "データ追加3GB（30日間）",
                                                "price": "990円",
                                                "is_3ds_topping": true
                                            }
                                        }
                                    }
                                },
                                {
                                    "data": {
                                        "id": "SKU_TILE_ONLY",
                                        "name": { "title": "データ使い放題（24時間）" },
                                        "validity": { "title": "24時間" },
                                        "price": { "title": "330円" }
                                    }
                                }
                            ]
                        }
                    },
                    {
                        "type": "addon-section",
                        "data": {
                            "sectionHeader": { "title": "空セクション" },
                            "items": []
                        }
                    }
                ]
            }]
        }"#;
        let sections = parse_catalogue(raw);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].products.len(), 2);
        assert_eq!(sections[0].products[0].id, "SKU_POPUP");
        assert_eq!(sections[0].products[0].name, "データ追加3GB（30日間）");
        assert!(sections[0].products[0].requires_3ds);
        assert_eq!(sections[0].products[1].id, "SKU_TILE_ONLY");
        assert!(!sections[0].products[1].requires_3ds);
    }

    #[test]
    fn parse_profile_exact_path_matching_ignores_nested_help_and_order_history() {
        let raw = r#"{
            "widgets": [{
                "components": [
                    {
                        "type": "tile-credit-card",
                        "data": { "description": "xxxx-xxxx-xxxx-1234" },
                        "action": {
                            "type": "web_view",
                            "data": {
                                "web_view": {
                                    "link": "https://shop.povo.jp/manage/payment-details?webview=1",
                                    "exit_url": "/updateCardSuccess",
                                    "needs_xauth": true
                                }
                            }
                        }
                    },
                    {
                        "type": "tile-nav-right",
                        "data": { "title": "購入履歴" },
                        "action": {
                            "type": "web_view",
                            "data": {
                                "web_view": {
                                    "link": "https://shop.povo.jp/manage/order-history",
                                    "needs_xauth": true
                                }
                            }
                        }
                    },
                    {
                        "type": "tile-nav-right",
                        "data": {},
                        "action": {
                            "type": "web_view",
                            "data": {
                                "web_view": {
                                    "link": "https://shop.povo.jp/manage/order?webview=1",
                                    "exit_url": "/manageOrderClose",
                                    "needs_xauth": true
                                }
                            }
                        }
                    }
                ]
            }]
        }"#;
        let info = parse_profile_web(raw);
        assert_eq!(info.payment_masked.as_deref(), Some("xxxx-xxxx-xxxx-1234"));
        assert_eq!(info.web_pages.len(), 2);
        assert_eq!(info.web_pages[0].kind, PovoWebPageKind::Payment);
        assert_eq!(info.web_pages[1].kind, PovoWebPageKind::Contract);
    }

    #[test]
    fn parse_bills_past_upcoming_instant() {
        let raw = r#"{
            "data": {
                "past_bills": {
                    "list": [{
                        "billId": "B001",
                        "title": "2026年10月分",
                        "subtitleSuffix": "確定済み",
                        "type": "PAID",
                        "total": { "prefix": "¥", "value": 990 },
                        "time": 1761922800,
                        "actions": [{ "type": "pdf" }]
                    }]
                },
                "upcoming_bill": {
                    "total": { "prefix": "¥", "value": 330 },
                    "list": [{ "label": "次回請求予定", "amount": { "prefix": "¥", "value": 330 } }]
                },
                "instant_charges": { "list": [] }
            }
        }"#;
        let doc = parse_bills_document(raw).expect("bills");
        assert_eq!(doc.past.len(), 1);
        assert_eq!(doc.past[0].status, BillStatus::Paid);
        assert!(doc.past[0].has_pdf);
        assert_eq!(doc.past[0].time_epoch_millis, Some(1761922800000));
        assert_eq!(doc.upcoming.len(), 1);
    }

    #[test]
    fn suspension_faq_example_and_boundaries() {
        // 30-day topping bought Jan 1 -> expires Jan 31 -> count starts Feb 1 -> +180 days = Jul 30 -> suspends Jul 31
        let expiry = expiry_from_purchase_date("2025-01-01", 30).unwrap();
        assert_eq!(expiry, "2025-01-31");
        let forecast =
            calculate_suspension_forecast(&expiry, NaiveDate::from_ymd_opt(2025, 2, 1).unwrap())
                .unwrap();
        assert_eq!(forecast.suspends_on, "2025-07-31");
        assert_eq!(forecast.days_left, 180);
        assert!(!forecast.overdue);

        let on_suspension_day =
            calculate_suspension_forecast(&expiry, NaiveDate::from_ymd_opt(2025, 7, 31).unwrap())
                .unwrap();
        assert_eq!(on_suspension_day.days_left, 0);
        assert!(!on_suspension_day.overdue);

        let overdue =
            calculate_suspension_forecast(&expiry, NaiveDate::from_ymd_opt(2025, 8, 2).unwrap())
                .unwrap();
        assert_eq!(overdue.days_left, -2);
        assert!(overdue.overdue);
    }

    #[test]
    fn money_formatting_places_yen_word_after_amount_and_drops_redundant_jpy() {
        assert_eq!(format_money(0.0, Some("円"), Some("JPY")), "0円");
        assert_eq!(format_money(21100.0, Some("円"), Some("JPY")), "21,100円");
        assert_eq!(format_money(990.0, Some("¥"), Some("JPY")), "¥990");
        assert_eq!(format_money(330.0, None, Some("JPY")), "330円");
        assert_eq!(format_money(100.0, None, None), "100円");
    }
}
