;; clarity: 2
;; expect: clarity code run at deployment
;; lucid: // lucidc import: code run at deployment
;; lucid: (var-set started true)
;; lucid: return started;
(define-data-var started bool false)
(var-set started true)
(print "deployed")
(define-read-only (is-started) (var-get started))
