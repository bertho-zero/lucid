;; clarity: 2
;; expect: refused Clarinet refuses this Clarity in Clarity 7: expression types returned by the arms of 'if' must match
;; at: 6
(define-read-only (fetch (c bool))
  (+ (let ((a u1)) a)
     (get a (if c {a: u1} {a: u1, b: true}))))
