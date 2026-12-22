# OmniRoute on Dokploy

Point the Dokploy Compose service at `dokploy/runner-web/compose.yml` on `main`.
Set the initial password and public URL in Dokploy using `.env.example` as a
starting point. Keep the existing `.env` and named volumes on redeploy. The
external `dokploy-network` must already exist.

`compose.yml` sets the container memory limit, reservation, Node heap and chat
admission budgets. These values override the same keys in Dokploy's `.env`.
Change them together in Compose. A redeploy can interrupt active streams.

After deployment, check the `omniroute` container's health, memory limit and
reservation with `docker inspect --format '{{.State.Health.Status}} {{.HostConfig.Memory}} {{.HostConfig.MemoryReservation}}' omniroute`.
Check the router logs for `chat_admission_busy` under normal agent traffic.

Manage model combos in OmniRoute. Repository pushes do not modify them.
