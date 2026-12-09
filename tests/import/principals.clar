;; clarity: 2
;; expect: lucid
;; lucid: tx.sender.is_standard()
;; lucid: tx.sender.destruct()
;; lucid: principal.construct(0x1a, 0x0000000000000000000000000000000000000000)
;; lucid: principal.of(0x03
(define-read-only (standard) (is-standard tx-sender))
(define-read-only (parts) (principal-destruct? tx-sender))
(define-read-only (built) (principal-construct? 0x1a 0x0000000000000000000000000000000000000000))
(define-read-only (named) (principal-construct? 0x1a 0x0000000000000000000000000000000000000000 "token"))
(define-read-only (from-key) (principal-of? 0x03adb8de4bfb65db2cfd6120d55c6526ae9c52e675db7e47308636534ba7786110))
