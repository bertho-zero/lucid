;; clarity: 1
;; expect: lucid
;; migration: `block-height` (Clarity 1
;; lucid: block.tenure_height > 0
(define-read-only (height) (> block-height u0))
