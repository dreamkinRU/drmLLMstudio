# Remote CAS probe

Branch: engineering/ledger/cas-probe-155
Parent: 11272e8512a06eb9185e0aac94ee77e908841b20
Contender A: e6a1a11f4320d9c9b559722c7c9eb5b65c7a1c73
Contender B: c00aaefc4bb089d257955dbdfffae8fcc6cd9efb

Two update_ref calls submitted concurrently with expected_sha equal to parent and force=false.
A returned success=true; B returned generic UNKNOWN Action failed.
Readback: "{\"schema\":1,\"leases\":{\"probe\":{\"owner\":\"probe-a\",\"fence\":1,\"expires\":100}},\"publications\":{}}".

This is evidence for one competing update experiment, not proof of branch protection,
HTTP adapter behavior, or atomic publication to another ref. Generic error does not
identify the server rejection reason. Probe trees intentionally contain only ledger.json.
