-- dns's operations for the kit's bench: replacing the whole table of records from a zone string. No library does
-- this work under neoc, so the reference is the same work in Luau on Lute; the unit benches count the instructions.
local harness = require("harness")
local dns = require("dns")

local lines = {}
for i = 1, 200 do
    lines[i] = "host" .. i .. ".home.arpa 10.0.0." .. (i % 250 + 1) .. (i % 2 == 0 and " subdomains" or "")
end
local zone = table.concat(lines, "\n")

harness.run({
    {
        name = "set_zone_200",
        fn = function()
            return dns.set_zone(zone)
        end,
        check = function(ok)
            return ok
        end,
    },
})
