;; clarity: 2
;; expect: lucid
;; lucid: { a: 1, b: "x" }
;; lucid: { a: 1u, b: 2u }.b
;; lucid: { ...{ a: 1u, b: 2u }, b: 3u }
;; lucid: { ...{ a: 4u }, a: 1, b: 2 }
;; lucid: clarity::merge(base(), patch())
;; lucid: { `L`: 1, low: 2 }
;; lucid: .`L`
(define-read-only (make) { a: u1, b: "x" })
(define-read-only (made) (tuple (a u1) (b u2)))
(define-read-only (field) (get b { a: u1, b: u2 }))
(define-read-only (merged) (merge { a: u1, b: u2 } { b: u3 }))
(define-read-only (merged-first) (merge { a: u4 } { a: u1, b: u2 }))
(define-private (base) { a: u1, b: u2 })
(define-private (patch) { b: u7 })
(define-read-only (merged-values) (merge (base) (patch)))
;; Fields in capitals, written between backticks (17a).
(define-read-only (capitals) { L: u1, low: u2 })
(define-read-only (capital-field) (get L { L: u5 }))
(define-read-only (compact) {a:u1,b:u2})
