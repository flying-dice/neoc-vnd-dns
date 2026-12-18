-- dns's Lute reference: the same work as `set_records`, done by a Luau script on Lute: each record's name lower-cased
-- and stripped of a trailing dot, its address checked as an IP address, the table replaced as a whole. Lute has no DNS
-- server to compare with, so `serve` (a thread and a socket) has no reference; the unit tests send real queries.
local harness = require("./harness")
local process = require("@lute/process")

local records = {}
for i = 1, 200 do
	records[i] = { name = "host" .. i .. ".home.arpa", address = "10.0.0." .. (i % 250 + 1), subdomains = i % 2 == 0 }
end

local table_of = {}

harness.run({
	{
		name = "set_records_200",
		fn = function()
			local table_in = {}
			for i, record in records do
				local a, b, c, d = string.match(record.address, "^(%d+)%.(%d+)%.(%d+)%.(%d+)$")
				if not (a and tonumber(a) <= 255 and tonumber(b) <= 255 and tonumber(c) <= 255 and tonumber(d) <= 255) then
					return nil
				end
				table_in[i] = { name = string.lower((string.gsub(record.name, "%.$", ""))), address = record.address, subdomains = record.subdomains == true }
			end
			table_of = table_in
			return true
		end,
		check = function(ok)
			return ok
		end,
	},
}, process.args)
