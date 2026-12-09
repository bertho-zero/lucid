;; clarity: 1
;; expect: lucid
;; lucid: [4, 5][1]
;; lucid: [4u, 5u].index_of(5u)
(define-read-only (element) (element-at (list u4 u5) u1))
(define-read-only (index) (index-of (list u4 u5) u5))
