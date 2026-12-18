Feature: Serve DNS for names a script owns
  As a script author
  I want a DNS server whose records I replace as a whole
  So that the names of my apps resolve without running a resolver of my own

  Scenario: A server is up on a free port, and asking again changes nothing
    When I run
      """
      local port = assert(dns.serve({ address = "127.0.0.1", port = 0 }))
      return port > 0 and assert(dns.serve({ address = "127.0.0.1", port = port })) == port
      """
    Then I get the value true

  Scenario: Records are replaced as a whole, with or without subdomains and with an IPv6 address
    When I run
      """
      assert(dns.set_records({
        { name = "app.home.arpa", address = "10.0.0.2", subdomains = true },
        { name = "v6.home.arpa.", address = "fd00::1" },
      }))
      return assert(dns.set_records({}))
      """
    Then I get the value true

  Scenario: An address that cannot be bound is refused with its kind
    When I get the error kind of dns.serve({ address = "not-an-ip", port = 1 })
    Then I get the value "bind"

  Scenario: A record that is not an IP address is refused with its kind
    When I get the error kind of dns.set_records({ { name = "a", address = "nope" } })
    Then I get the value "bad_address"
