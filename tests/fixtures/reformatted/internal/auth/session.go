package auth
import ( "context"; "time"; "example.com/app/internal/store" )
const MaxTTL   time.Duration = 48 * time.Hour // value changed, still same surface
const (
	KindUser = iota
	kindInternal
)
type Session struct { UserID string `json:"user_id"`; ExpiresAt time.Time
	token string
	store.Record }
/* a block comment */ func Refresh(
	ctx context.Context,
	s *Session, // the session
	deviceID string,
) (Session, error) {
	panic("different body")
}
func refreshLocked(s *Session) { println() }
