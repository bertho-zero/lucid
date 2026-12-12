;; clarity: 2
;; expect: refused Clarity 7 refuses this Clarity, which Clarity 2 admitted: `.replace_at(index, item)` replaces one element with another of length 1, found Buff<0>
(define-read-only (r) (replace-at? 0x0102 u0 0x))
