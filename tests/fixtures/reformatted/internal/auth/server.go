package auth

import "net/http"

// Store persists sessions.
type Store interface {
	Get(ctx context.Context, id string) (*Session, error)
	Put(ctx context.Context, s *Session) error
	io.Closer
	evict(id string)
}

// Server serves the auth endpoints.
type Server struct {
	mux *http.ServeMux
}

type Option func(*Server)

func NewServer[T any](opts ...Option) *Server { return &Server{} }

func (s *Server)   ServeHTTP(w http.ResponseWriter, r *http.Request) {}

func (srv *Server) handleLogin(w http.ResponseWriter, r *http.Request) {}

var DefaultTimeout, retries = 30, 3

type cache map[string][]byte
