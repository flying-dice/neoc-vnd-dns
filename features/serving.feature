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

  Scenario: A zone is one string with a record per line, replaced as a whole
    When I run
      """
      assert(dns.set_zone("app.home.arpa 10.0.0.2 subdomains\n\nv6.home.arpa. fd00::1\n"))
      return assert(dns.set_zone(""))
      """
    Then I get the value true

  Scenario: A zone line that is not `name address [subdomains]` is refused with its kind
    When I get the error kind of dns.set_zone("only-a-name")
    Then I get the value "bad_line"

  Scenario: A zone line with a third word that is not subdomains is refused with its kind
    When I get the error kind of dns.set_zone("a 10.0.0.1 wild")
    Then I get the value "bad_line"

  Scenario: A zone line with a fourth word is refused with its kind
    When I get the error kind of dns.set_zone("a 10.0.0.1 subdomains more")
    Then I get the value "bad_line"

  Scenario: A zone address that is not an IP address is refused with its kind
    When I get the error kind of dns.set_zone("a nope")
    Then I get the value "bad_address"

  Scenario: An address that cannot be bound is refused with its kind
    When I get the error kind of dns.serve({ address = "not-an-ip", port = 1 })
    Then I get the value "bind"

  Scenario: An address that is valid but not this machine's is refused with its kind
    When I get the error kind of dns.serve({ address = "192.0.2.1", port = 0 })
    Then I get the value "bind"

  Scenario: A record that is not an IP address is refused with its kind
    When I get the error kind of dns.set_records({ { name = "a", address = "nope" } })
    Then I get the value "bad_address"

  Scenario: A script's server answers A and AAAA queries on the wire
    Given a script serves app.home.arpa as 10.0.0.2 with subdomains and v6.home.arpa as fd00::1
    When I ask for A of app.home.arpa
    Then the answer is 10.0.0.2
    When I ask for A of www.app.home.arpa
    Then the answer is 10.0.0.2
    When I ask for AAAA of v6.home.arpa
    Then the answer is fd00::1
    When I ask for A of v6.home.arpa
    Then the answer is empty
    When I ask for A of nothing.example
    Then the answer is NXDOMAIN
    When I send a malformed packet
    Then there is no reply
    When I send a question with a compression pointer
    Then there is no reply
    And the script ends
