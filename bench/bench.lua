-- dns's operations for the kit's bench: replacing the whole table of records. No library does this work under
-- neoc, so there is no reference; the unit benches count the instructions of the same calls.
local harness = require("harness")
local dns = require("dns")

local records = {}
for i = 1, 200 do
    records[i] = { name = "host" .. i .. ".home.arpa", address = "10.0.0." .. (i % 250 + 1), subdomains = i % 2 == 0 }
end

harness.run({
    {
        name = "set_records_200",
        fn = function()
            return dns.set_records(records)
        end,
        check = function(ok)
            return ok
        end,
    },
})
