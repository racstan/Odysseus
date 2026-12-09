# Risks

## r1 First start of Hermes takes minutes
- likelihood: high
- impact: medium
- reduce it by: Odysseus shows a "starting" status card during the about-3-minute first start; later starts take about 4 s.
- owner: your AI
- goals: hermes-backend
- status: reduced

## r2 Hermes changes break the ACP bridge
- likelihood: medium
- impact: high
- reduce it by: Translation unit tests plus the ignored live round-trip test (ODYSSEUS_TEST_HERMES_HOME); rerun it after each Hermes upgrade.
- owner: your AI
- goals: hermes-backend
- status: reduced
