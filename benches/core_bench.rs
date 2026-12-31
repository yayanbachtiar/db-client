//! Zero-dependency micro-benchmarks for Latch's pure-Rust hot paths.
//! Run with: `cargo bench --bench core_bench`

use std::collections::HashMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use latch::autocomplete;
use latch::driver::{ColumnInfo, DbKind, SortDirection, TableFilter, TableInfo, TablePageRequest};
use latch::masking::{MaskStrategy, default_mask_rules, mask_value, match_column_rule};
use latch::query_builder::build_table_page_sql_for;
use latch::sql_script::split_statements;

fn bench<F: FnMut()>(name: &str, warmup: usize, iterations: usize, mut f: F) {
    for _ in 0..warmup {
        f();
    }
    let mut samples: Vec<Duration> = Vec::with_capacity(iterations);
    let total_start = Instant::now();
    for _ in 0..iterations {
        let t0 = Instant::now();
        f();
        samples.push(t0.elapsed());
    }
    let total = total_start.elapsed();
    samples.sort();
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95) / 100];
    let ops_per_sec = iterations as f64 / total.as_secs_f64().max(1e-9);
    println!(
        "| `{name}` | {iterations} | {:.2} µs | {:.2} µs | {:.0} ops/s |",
        median.as_secs_f64() * 1_000_000.0,
        p95.as_secs_f64() * 1_000_000.0,
        ops_per_sec
    );
}

fn main() {
    println!("### Core Micro-Benchmarks (`core_bench`)");
    println!();
    println!("| Benchmark | Iterations | Median | p95 | Throughput |");
    println!("| :--- | ---: | ---: | ---: | ---: |");

    // 1. SQL script splitter on a 25-statement realistic migration/query script
    let mut script = String::new();
    for i in 0..25 {
        script.push_str(&format!(
            "-- Block {i}\nSELECT id, email, total_usd FROM \"public\".\"orders\" WHERE id > {i} AND note <> 'a;b;c';\n"
        ));
    }
    script.push_str("DO $$ BEGIN PERFORM 'x;y'; END $$;");
    bench("sql_script::split_statements (26 stmts)", 200, 2_000, || {
        black_box(split_statements(black_box(&script)));
    });

    // 2. PII masking rules + partial masking across realistic column names
    let rules = default_mask_rules();
    let sample_cols = [
        ("id", "10482"),
        ("customer_email", "nadia.rahma@example.com"),
        ("phone_number", "+6281234567890"),
        ("api_token", "sk_live_99381234abcd"),
        ("status", "paid"),
        ("nik", "3171012345678901"),
    ];
    bench("masking::match_and_mask (6 cols)", 500, 5_000, || {
        for (col, val) in sample_cols {
            if let Some(rule) = match_column_rule(black_box(col), black_box(&rules)) {
                black_box(mask_value(black_box(val), rule.strategy));
            }
        }
    });

    bench("masking::hash_preview (email)", 500, 10_000, || {
        black_box(mask_value(
            black_box("nadia.rahma@example.com"),
            MaskStrategy::HashPreview,
        ));
    });

    // 3. Query builder typed parameterized paging SQL
    let req = TablePageRequest {
        schema: "public".into(),
        table: "orders".into(),
        filters: vec![
            TableFilter {
                column: "status".into(),
                operator: "IN".into(),
                value: "paid,pending,refunded".into(),
                is_numeric: false,
                data_type: Some("text".into()),
            },
            TableFilter {
                column: "total_usd".into(),
                operator: ">=".into(),
                value: "100".into(),
                is_numeric: true,
                data_type: Some("numeric".into()),
            },
        ],
        raw_where: Some("deleted_at IS NULL".into()),
        sort_column: Some("created_at".into()),
        sort_direction: SortDirection::Desc,
        limit: 51,
        offset: 100,
    };
    bench("query_builder::build_table_page_sql (PG)", 500, 5_000, || {
        black_box(build_table_page_sql_for(DbKind::Postgres, black_box(&req)).unwrap());
    });

    // 4. Autocomplete ranking with aliases & cached columns
    let tables = vec![
        TableInfo {
            schema: "public".into(),
            name: "orders".into(),
            estimated_rows: 1_000_000,
            has_primary_key: true,
        },
        TableInfo {
            schema: "public".into(),
            name: "customers".into(),
            estimated_rows: 50_000,
            has_primary_key: true,
        },
    ];
    let mut cols = HashMap::new();
    cols.insert(
        "orders".into(),
        vec![
            ColumnInfo {
                name: "id".into(),
                data_type: "bigint".into(),
                is_primary_key: true,
                is_numeric: true,
                ..Default::default()
            },
            ColumnInfo {
                name: "customer_email".into(),
                data_type: "text".into(),
                ..Default::default()
            },
            ColumnInfo {
                name: "status".into(),
                data_type: "text".into(),
                ..Default::default()
            },
            ColumnInfo {
                name: "total_usd".into(),
                data_type: "numeric".into(),
                is_numeric: true,
                ..Default::default()
            },
        ],
    );
    let ac_sql = "SELECT o.cu FROM orders o JOIN customers c ON c.id = o.id WHERE o.status = 'paid'";
    let cursor = "SELECT o.cu".chars().count();
    bench("autocomplete::suggest (alias dot)", 200, 3_000, || {
        black_box(autocomplete::suggest(
            black_box(ac_sql),
            cursor,
            black_box(&tables),
            black_box(&cols),
            8,
        ));
    });
}
