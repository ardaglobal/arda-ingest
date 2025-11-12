import { BrowserRouter, Routes, Route } from 'react-router-dom';
import UploadPage from './pages/UploadPage';
import DocumentPage from './pages/DocumentPage';
import BatchDocumentsPage from './pages/BatchDocumentsPage';

function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<UploadPage />} />
        <Route path="/document/:id" element={<DocumentPage />} />
        <Route path="/batch" element={<BatchDocumentsPage />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;
