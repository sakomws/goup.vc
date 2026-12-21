# Metrics and health probes

Set `metrics.addr` (or `OCG_METRICS__ADDR`) to a private socket address to
enable Prometheus metrics. The dedicated listener exposes only `/metrics`;
the public application router does not expose metrics.

The public server exposes:

- `/health-check` for compatibility with existing readiness checks.
- `/livez` as a database-free process liveness check.

Metrics cover bounded-label HTTP request counts and latency, PostgreSQL pool
state, worker lifecycle state, and durable queue backlog/age. Queue health
includes badge awards, notifications, payment jobs, meeting reconciliation,
and enrollment holds. The queue-health SQL is intentionally kept in sync with
the fork's GOUP payment and notification workers.

Do not bind the metrics listener to an internet-facing address. Startup rejects
a metrics address that conflicts with the public HTTP listener.
