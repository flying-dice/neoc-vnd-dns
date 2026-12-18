//! Unit benches: instructions per call of the module's own functions, counted by callgrind (gungraun), with Luau
//! embedded. Deterministic, so a change of 1% shows. The neoc module kit runs them (`kit units`, and
//! `-- --save-baseline=NAME` / `-- --baseline=NAME` to compare).

use std::hint::black_box;

use gungraun::prelude::*;
use neoc_module::mlua::prelude::*;

/// A Lua state as neoc sets one up, and `set_records` with 200 records to pass it.
fn records() -> (Lua, LuaFunction, LuaTable) {
    let lua = neoc_module::testing::lua();
    let exports = dns::dns(&lua).unwrap();
    let table = lua.create_table().unwrap();
    for i in 1..=200 {
        let record = lua.create_table().unwrap();
        record.set("name", format!("host{i}.home.arpa")).unwrap();
        record
            .set("address", format!("10.0.0.{}", i % 250 + 1))
            .unwrap();
        record.set("subdomains", i % 2 == 0).unwrap();
        table.push(record).unwrap();
    }
    (lua, exports.get("set_records").unwrap(), table)
}

// set_records: 200 records in, the table replaced.
#[library_benchmark]
#[bench::two_hundred(setup = records)]
fn set_records(
    (lua, set, table): (Lua, LuaFunction, LuaTable),
) -> (Lua, LuaFunction, LuaMultiValue) {
    let result: LuaMultiValue = black_box(&set).call(table).unwrap();
    (lua, set, result)
}

/// A Lua state, `set_zone` and a 200-line zone to pass it.
fn zone() -> (Lua, LuaFunction, String) {
    let lua = neoc_module::testing::lua();
    let exports = dns::dns(&lua).unwrap();
    let zone = (1..=200)
        .map(|i| {
            let flag = if i % 2 == 0 { " subdomains" } else { "" };
            format!("host{i}.home.arpa 10.0.0.{}{flag}", i % 250 + 1)
        })
        .collect::<Vec<_>>()
        .join("\n");
    (lua, exports.get("set_zone").unwrap(), zone)
}

// set_zone: a 200-line zone in, the table replaced.
#[library_benchmark]
#[bench::two_hundred(setup = zone)]
fn set_zone((lua, set, zone): (Lua, LuaFunction, String)) -> (Lua, LuaFunction, LuaMultiValue) {
    let result: LuaMultiValue = black_box(&set).call(zone).unwrap();
    (lua, set, result)
}

library_benchmark_group!(name = units; benchmarks = set_records, set_zone);
main!(library_benchmark_groups = units);
