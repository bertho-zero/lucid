;; clarity: 2
;; expect: lucid
;; lucid: true // counted once
;; lucid: false // never
;; lucid: ok(v) => {
;; lucid: true // ok
;; lucid: false // err
;; A comment ends a branch of a `match`: the branch is a block, the comma after it (step 17k).
(define-map tallies uint uint)
(define-data-var last uint u0)
(define-read-only (counted)
  (match (map-get? tallies (var-get last))
    found true  ;; counted once
    false
  )
)
(define-read-only (twice)
  (match (map-get? tallies (var-get last))
    found ;; the tally
      (> found u1) ;; more than one
    ;; none yet
    false ;; never
  )
)
(define-private (verdict) (if (is-eq (var-get last) u0) (ok u1) (err u2)))
(define-read-only (checked)
  (match (verdict)
    v true ;; ok
    e false ;; err
  )
)
