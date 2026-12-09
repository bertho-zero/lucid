;; clarity: 2
;; expect: refused `get-block-info?` of Clarity 1 and 2
(define-read-only (when) (get-block-info? time u1))
