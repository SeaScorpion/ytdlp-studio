import { Component, type ReactNode } from "react";
import { Button } from "./kit";

/** Keeps a fault in one screen from taking down the others. */
export class Guard extends Component<{ children: ReactNode }, { error?: Error }> {
  state: { error?: Error } = {};
  static getDerivedStateFromError(error: Error) { return { error }; }
  render() { return this.state.error ? <div className="empty"><p>This screen stopped working: {this.state.error.message}</p><Button onClick={() => this.setState({ error: undefined })}>Reload screen</Button></div> : this.props.children; }
}
