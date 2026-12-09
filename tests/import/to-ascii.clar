;; clarity: 4
;; expect: lucid
;; lucid: clarity::`to-ascii?`(true)
(define-read-only (text) (to-ascii? true))
(define-read-only (number) (to-ascii? u17))
