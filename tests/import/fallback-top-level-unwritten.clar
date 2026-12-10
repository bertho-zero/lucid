;; clarity: 2
;; expect: clarity code run at deployment: line 12: `let` in an expression: Lucid has no block expression
;; lucid: (var-set n u1)
;; lucid: (print (+ u1 (let ((a u2)) a)))
;; lucid: (var-set n (+ (var-get n) u1))
;; Code run at deployment of which one form has no Lucid form (step 18d): all of it stays in
;; blocks, each at its place, under the reason.
(define-data-var n uint u0)
(var-set n u1)
(define-read-only (get-n) (var-get n))
;; This one.
(print (+ u1 (let ((a u2)) a)))
(var-set n (+ (var-get n) u1))
