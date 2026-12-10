;; clarity: 2
;; expect: clarity code run at deployment: the value of `snapshot`, declared after it, reads the state (`var-get`)
;; lucid: (var-set log u1)
;; lucid: const SNAPSHOT = log;
;; lucid: (var-set log u2) (print "deployed")
;; lucid: return SNAPSHOT;
;; Code run at deployment that a constant declared after it reads (step 18d): `init` runs after
;; every declaration, so the code stays in blocks, each at its place.
(define-data-var log uint u0)
(var-set log u1)
(define-constant snapshot (var-get log))
(var-set log u2)
(print "deployed")
(define-read-only (get-snapshot) snapshot)
(define-read-only (get-log) (var-get log))
