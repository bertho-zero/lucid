;; clarity: 2
;; expect: refused the binding `limit` in `f` has the name of a definition
(define-constant limit u5)
(define-read-only (f) (let ((limit u1)) limit))
