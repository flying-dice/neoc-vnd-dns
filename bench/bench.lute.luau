-- dns's Lute reference: the same work as `set_zone`, done by a Luau script on Lute: the zone string split into
-- lines, each name lower-cased and stripped of a trailing dot, its address checked as an IP address, the table
-- replaced as a whole. Lute has no DNS server to compare with, so `serve` has no reference; the unit tests send
-- real queries.
local harness = require("./harness")
local process = require("@lute/process")

local lines = {}
for i = 1, 200 do
	lines[i] = "host" .. i .. ".home.arpa 10.0.0." .. (i % 250 + 1) .. (i % 2 == 0 and " subdomains" or "")
end
local zone = table.concat(lines, "\n")

local table_of = {}

harness.run({
	{
		name = "set_zone_200",
		fn = function()
			local table_in = {}
			for line in string.gmatch(zone, "[^\n]+") do
				local name, address, flag = string.match(line, "^%s*(%S+)%s+(%S+)%s*(%S*)%s*$")
				if not name or (flag ~= "" and flag ~= "subdomains") then
					return nil
				end
				local a, b, c, d = string.match(address, "^(%d+)%.(%d+)%.(%d+)%.(%d+)$")
				if not (a and tonumber(a) <= 255 and tonumber(b) <= 255 and tonumber(c) <= 255 and tonumber(d) <= 255) then
					return nil
				end
				table.insert(table_in, { name = string.lower((string.gsub(name, "%.$", ""))), address = address, subdomains = flag == "subdomains" })
			end
			table_of = table_in
			return true
		end,
		check = function(ok)
			return ok
		end,
	},
}, process.args)
