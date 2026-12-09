;; clarity: 2
;; expect: refused `at-block` reads the state of a past block
(define-data-var n uint u0)
(define-read-only (past) (at-block 0x0000000000000000000000000000000000000000000000000000000000000000 (var-get n)))
