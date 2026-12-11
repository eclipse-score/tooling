requirements "Assumed System Requirements" {
{ASSUMED_SYSTEM_REQ_SOURCES}
}

requirements "Feature Requirements" {
{FEAT_REQ_SOURCES}
}

requirements "Component Requirements" {
{COMP_REQ_SOURCES}
{COMP_REQ_REQUIRES}
}

implementation "Architecture" {
{ARCH_SOURCES}
  trace to: "Component Requirements";
}

activity "Unit Test" {
{UNIT_TEST_SOURCES}
{TEST_TRACE_TO}
}

activity "Integration Test" {
{INTEGRATION_TEST_SOURCES}
{TEST_TRACE_TO}
}
