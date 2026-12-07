;; Reference written by hand: the program of Storage.luc in Clarity (tests/storage.mjs).
(define-constant ERR_UNKNOWN (err u404))
(define-constant ERR_TAKEN (err u409))
(define-constant ERR_RANGE (err u416))
(define-constant CAP u1000)

(define-map balances principal uint)
(define-map proposals uint { executed: bool, votes: uint, title: (string-ascii 8) })
(define-map notes uint (optional uint))
(define-data-var total uint u0)
(define-data-var drift int 0)
(define-data-var config { fee: uint, paused: bool, inner: { low: uint, high: uint } }
  { fee: u1, paused: false, inner: { low: u1, high: u2 } })
(define-data-var journal (list 4 uint) (list u0 u0 u0 u0))
(define-fungible-token gold CAP)
(define-fungible-token copper)

(define-public (credit (who principal) (amount uint))
  (begin
    (map-set balances who (+ (default-to u0 (map-get? balances who)) amount))
    (var-set total (+ (var-get total) amount))
    (ok (default-to u0 (map-get? balances who)))))

(define-read-only (balance-of (who principal))
  (map-get? balances who))

(define-public (set-result (who principal) (amount uint))
  (ok (map-set balances who amount)))

(define-public (insert-result (who principal) (amount uint))
  (ok (map-insert balances who amount)))

(define-public (insert-once (who principal) (amount uint))
  (begin
    (asserts! (map-insert balances who amount) ERR_TAKEN)
    (ok true)))

(define-public (insert-ignored (who principal) (amount uint))
  (begin
    (map-insert balances who amount)
    (ok (default-to u0 (map-get? balances who)))))

(define-public (delete-result (who principal))
  (ok (map-delete balances who)))

(define-public (note (id uint) (value (optional uint)))
  (begin
    (map-set notes id value)
    (ok true)))

(define-read-only (note-of (id uint))
  (map-get? notes id))

(define-private (key-of (who principal))
  (begin (print "key") who))

(define-private (value-of (amount uint))
  (begin (print "value") amount))

(define-public (ordered (who principal) (amount uint))
  (begin
    (map-set balances (key-of who) (value-of amount))
    (ok true)))

(define-public (arithmetic (amount uint))
  (begin
    (var-set total (+ (var-get total) amount))
    (var-set total (- (var-get total) u1))
    (var-set total (* (var-get total) u3))
    (var-set total (/ (var-get total) u2))
    (var-set total (mod (var-get total) u1000))
    (ok (var-get total))))

(define-public (signed (step int))
  (begin
    (var-set drift (- (var-get drift) step))
    (var-set drift (+ (var-get drift) 2))
    (var-set drift (* (var-get drift) -1))
    (ok (var-get drift))))

(define-public (withdraw (amount uint))
  (begin
    (var-set total (- (var-get total) amount))
    (ok (var-get total))))

(define-public (open (id uint) (title (string-ascii 8)))
  (begin
    (asserts! (map-insert proposals id { executed: false, votes: u0, title: title }) ERR_TAKEN)
    (ok true)))

(define-public (vote (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (map-set proposals id (merge proposal { votes: (+ (get votes proposal) u1) }))
    (ok (+ (get votes proposal) u1))))

(define-public (execute (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (map-set proposals id (merge proposal { executed: true, votes: u0 }))
    (ok true)))

(define-read-only (proposal-of (id uint))
  (map-get? proposals id))

(define-public (announce (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (print (merge proposal { event: "announce", id: id }))
    (ok true)))

(define-public (announce-last (id uint))
  (let ((proposal (unwrap! (map-get? proposals id) ERR_UNKNOWN)))
    (print (merge { event: "announce", id: id, votes: 0 } proposal))
    (ok true)))

(define-public (set-fee (fee uint))
  (begin
    (var-set config (merge (var-get config) { fee: u5 }))
    (var-set config (merge (var-get config)
      { fee: (+ (get fee (var-get config)) fee), inner: (merge (get inner (var-get config)) { high: u9 }) }))
    (ok (var-get config))))

(define-private (bump)
  (begin
    (var-set config (merge (var-get config) { fee: (+ (get fee (var-get config)) u100), paused: false }))
    (print (var-get config))
    u7))

(define-public (order)
  (begin
    (var-set config (merge (var-get config) { paused: true, fee: (bump) }))
    (ok (var-get config))))

(define-public (order-last)
  (ok (merge { round: (bump), paused: true } (var-get config))))

(define-public (replace (i uint) (value uint))
  (begin
    (var-set journal (unwrap! (replace-at? (var-get journal) i value) ERR_RANGE))
    (ok (var-get journal))))

(define-public (mint-gold (amount uint))
  (ft-mint? gold amount tx-sender))

(define-public (mint-copper (amount uint))
  (ft-mint? copper amount tx-sender))

(define-read-only (supplies)
  { gold: (ft-get-supply gold), copper: (ft-get-supply copper) })
